//! Scenario runner: executes a JSON scenario against the Rust Classic runtime and prints the same
//! trace as the Java oracle (`oracle/.../Scenario.java`) does for real Pekko.
//!
//! ```text
//! {"system": "name", "dispatcher": {"parallelism": 1, "throughput": 5}, "steps": [ {"op": "spawn", ...} ]}
//! ```
//!
//! Every step awaits whatever it observes (events, termination), or reports only invariants for
//! races, so traces are deterministic and never depend on a JVM-vs-Rust interleaving.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use crate::child_names::{self, Held};
use crate::json::{Value, parse_value, write_str, write_text};
use crate::jvm_view::{self, Jvm, Thrown};
use rakka_actor::actor::WatchError;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{
    Actor, ActorContext, ActorIdentity, AnyMessage, Handled, Identify, Kill, PoisonPill, Props,
    ReceiveTimeout, default_pre_restart,
};
use rakka_actor::actor::selection::ActorSelection;
use rakka_actor::actor::supervision::{
    AllForOneStrategy, Directive, OneForOneStrategy, SupervisorStrategy,
};
use rakka_actor::actor::system::{ActorSystem, Settings};
use rakka_actor::actor::{ActorError, ActorRef, ErrorClass, NumberFormatError};
use rakka_actor::dispatch::{Failed, Terminated};
use rakka_actor::event::{
    Channel, DeadLetter, DebugEvent, ErrorEvent, SuppressedDeadLetter, UnhandledMessage,
    WarningEvent,
};

/// How long an `await-*` step waits for its condition (override with `SCENARIO_AWAIT_MS`, e.g. when debugging).
fn await_timeout() -> Duration {
    Duration::from_millis(
        std::env::var("SCENARIO_AWAIT_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10_000),
    )
}

/// What an actor records; the JSON form is shared with the oracle.
#[derive(Clone)]
enum Event {
    PreStart,
    /// `supervisor.log-calls`: `supervisor_strategy` was called
    Strategy,
    /// `sender`: the `,"sender":…` field of an actor with `log-sender`, else empty
    PostStop {
        sender: String,
    },
    Received {
        msg: Msg,
        sender: String,
        n: Option<u64>,
    },
    PreRestart {
        reason: String,
        msg: Option<Msg>,
        sender: String,
    },
    PostRestart {
        reason: String,
        sender: String,
    },
    /// `supervisor.log-decisions`: the cause a decider was given and the directive it chose
    Decide {
        cause: String,
        directive: String,
        /// `supervisor.log-payload`: the fields of [`payload_json`], else empty
        payload: String,
    },
    DeadLetter {
        msg: Msg,
        sender: String,
        recipient: String,
    },
    SuppressedDeadLetter {
        msg: Msg,
        sender: String,
        recipient: String,
    },
    Unhandled {
        msg: Msg,
        sender: String,
        recipient: String,
    },
    /// `errors` channel: a published `Error`, already rendered
    Error(String),
    Terminated {
        actor: String,
        is: Option<String>,
        existence_confirmed: bool,
        address_terminated: bool,
        sender: String,
    },
    /// `post-stop-spawn` result, already rendered (`"ok":true,...` or the exception fields)
    PostStopSpawn(String),
    /// `post-stop-children`: what the `children` command answers in `postStop`
    PostStopChildren(String),
    /// `log-constructor`: what the context answered in the constructor, already rendered
    Constructed(String),
}

/// A message as the oracle renders it: strings verbatim, anything else by JVM class name.
#[derive(Clone, PartialEq)]
enum Msg {
    Text(String),
    Class(&'static str),
    /// an `ActorIdentity`: correlation id and the path of its reference
    Identity(String, Option<String>),
    /// a [`WatchMsg`]
    Custom(String),
    /// a [`QuietMsg`]
    Suppressed(String),
    /// a [`ReceiveTimeout`]: its duration in milliseconds
    ReceiveTimeout(u128),
    Unknown,
}

fn msg_of(m: &AnyMessage) -> Msg {
    if let Some(t) = m.downcast_ref::<String>() {
        Msg::Text(t.clone())
    } else if let Some(i) = m.downcast_ref::<ActorIdentity>() {
        let correlation = i.correlation_id.downcast_ref::<String>().cloned();
        let path = i.actor_ref.as_ref().map(path_str);
        Msg::Identity(correlation.unwrap_or_default(), path)
    } else if let Some(received) = m.downcast_ref::<ReceiveTimeout>() {
        Msg::ReceiveTimeout(received.timeout.as_millis())
    } else if m.is::<Kill>() {
        Msg::Class("org.apache.pekko.actor.Kill$")
    } else if let Some(custom) = m.downcast_ref::<WatchMsg>() {
        Msg::Custom(custom.0.clone())
    } else if let Some(quiet) = m.downcast_ref::<QuietMsg>() {
        Msg::Suppressed(quiet.0.clone())
    } else if m.is::<PoisonPill>() {
        Msg::Class("org.apache.pekko.actor.PoisonPill$")
    } else if m.is::<Failed>() {
        Msg::Class("org.apache.pekko.dispatch.sysmsg.Failed")
    } else if m.is::<Terminated>() {
        Msg::Class("org.apache.pekko.actor.Terminated")
    } else {
        Msg::Unknown
    }
}

fn msg_json(out: &mut String, m: &Msg) {
    match m {
        Msg::Text(t) => write_text(out, t),
        Msg::Class(c) => out.push_str(&format!("{{\"class\":\"{c}\"}}")),
        Msg::Identity(correlation, path) => {
            out.push_str("{\"identity\":");
            write_text(out, correlation);
            out.push_str(",\"ref\":");
            match path {
                Some(p) => write_text(out, p),
                None => out.push_str("null"),
            }
            out.push('}');
        }
        Msg::Custom(name) => {
            out.push_str("{\"custom\":");
            write_text(out, name);
            out.push('}');
        }
        Msg::Suppressed(name) => {
            out.push_str("{\"suppressed\":");
            write_text(out, name);
            out.push('}');
        }
        Msg::ReceiveTimeout(ms) => out.push_str(&format!("{{\"receiveTimeout\":{ms}}}")),
        Msg::Unknown => out.push_str("{\"class\":\"?\"}"),
    }
}

impl Event {
    fn json(&self) -> String {
        let mut o = String::new();
        let q = |o: &mut String, t: &str| write_text(o, t);
        match self {
            Event::PreStart => o.push_str("{\"ev\":\"pre-start\"}"),
            Event::Strategy => o.push_str("{\"ev\":\"strategy\"}"),
            Event::PostStop { sender } => o.push_str(&format!("{{\"ev\":\"post-stop\"{sender}}}")),
            Event::Received { msg, sender, n } => {
                o.push_str("{\"ev\":\"received\",\"msg\":");
                msg_json(&mut o, msg);
                o.push_str(",\"sender\":");
                q(&mut o, sender);
                if let Some(n) = n {
                    o.push_str(&format!(",\"n\":{n}"));
                }
                o.push('}');
            }
            Event::PreRestart {
                reason,
                msg,
                sender,
            } => {
                o.push_str("{\"ev\":\"pre-restart\",\"reason\":");
                q(&mut o, reason);
                o.push_str(",\"msg\":");
                match msg {
                    Some(m) => msg_json(&mut o, m),
                    None => o.push_str("null"),
                }
                o.push_str(sender);
                o.push('}');
            }
            Event::PostRestart { reason, sender } => {
                o.push_str("{\"ev\":\"post-restart\",\"reason\":");
                q(&mut o, reason);
                o.push_str(sender);
                o.push('}');
            }
            Event::Decide {
                cause,
                directive,
                payload,
            } => {
                o.push_str("{\"ev\":\"decide\",\"cause\":");
                q(&mut o, cause);
                o.push_str(",\"directive\":");
                q(&mut o, directive);
                o.push_str(payload);
                o.push('}');
            }
            Event::Terminated {
                actor,
                is,
                existence_confirmed,
                address_terminated,
                sender,
            } => {
                o.push_str("{\"ev\":\"terminated\",\"actor\":");
                q(&mut o, actor);
                o.push_str(",\"is\":");
                match is {
                    Some(l) => q(&mut o, l),
                    None => o.push_str("null"),
                }
                o.push_str(&format!(",\"existenceConfirmed\":{existence_confirmed},\"addressTerminated\":{address_terminated},\"sender\":"));
                q(&mut o, sender);
                o.push('}');
            }
            Event::Error(rendered) | Event::Constructed(rendered) => o.push_str(rendered),
            Event::PostStopSpawn(r) => o.push_str(&format!("{{\"ev\":\"post-stop-spawn\",{r}}}")),
            Event::PostStopChildren(r) => {
                o.push_str(&format!("{{\"ev\":\"post-stop-children\",{r}}}"))
            }
            Event::DeadLetter {
                msg,
                sender,
                recipient,
            }
            | Event::SuppressedDeadLetter {
                msg,
                sender,
                recipient,
            }
            | Event::Unhandled {
                msg,
                sender,
                recipient,
            } => {
                o.push_str(match self {
                    Event::DeadLetter { .. } => "{\"ev\":\"dead-letter\"",
                    Event::SuppressedDeadLetter { .. } => "{\"ev\":\"suppressed-dead-letter\"",
                    _ => "{\"ev\":\"unhandled\"",
                });
                o.push_str(",\"msg\":");
                msg_json(&mut o, msg);
                o.push_str(",\"sender\":");
                q(&mut o, sender);
                o.push_str(",\"recipient\":");
                q(&mut o, recipient);
                o.push('}');
            }
        }
        o
    }
}

/// A named gate a supervisor's decider waits on.
type Hold = Arc<(Mutex<bool>, Condvar)>;

/// `supervisor: {...}` of a scripted actor.
#[derive(Clone)]
struct SupervisorCfg {
    max: i32,
    decider: HashMap<String, String>,
    log_decisions: bool,
    /// `log-payload`: a logged decision also shows what the cause carries
    log_payload: bool,
    hold: Option<String>,
    all_for_one: bool,
    /// `decider-throws`: the decider itself fails (IllegalStateException "decider") while deciding
    decider_throws: bool,
    /// the strategy's `loggingEnabled` (default true)
    logging: bool,
    /// `log-calls`: every call of `supervisor_strategy` records a `strategy` event
    log_calls: bool,
    /// `throw-on-call: n`: the n-th call of the label fails (IllegalStateException "strategy")
    throw_on_call: Option<u64>,
    /// `match: [[class, directive]]`: the first class the cause is a subtype of decides, else Escalate
    matching: Option<Vec<(String, String)>>,
    /// `stopping: true`: the runtime's `stoppingStrategy`
    stopping: bool,
    /// `interrupt-in: ["decider"]`
    interrupt_in: Vec<String>,
}

fn directive_named(name: &str) -> Option<Directive> {
    Some(match name {
        "resume" => Directive::Resume,
        "restart" => Directive::Restart,
        "stop" => Directive::Stop,
        "escalate" => Directive::Escalate,
        _ => return None,
    })
}

/// `throw-class`: the classes of the oracle's `ThrownClasses`, with the superclasses a user would declare. `checked` declares nothing.
fn thrown_class(kind: &str, message: &str) -> Thrown {
    let of = |class: &str| Thrown::new(class, Some(message));
    let local = |name: &str| of(&format!("pilot.ThrownClasses${name}"));
    let argument = "java.lang.IllegalArgumentException";
    let initialization = "org.apache.pekko.actor.ActorInitializationException";
    match kind {
        "user" => local("UserFailure").with_superclasses(["java.lang.RuntimeException"]),
        "checked" => local("CheckedFailure"),
        "child" => {
            local("ChildFailure").with_superclasses(["pilot.ThrownClasses$ParentFailure", argument])
        }
        "number" => of("java.lang.NumberFormatException").with_superclasses([argument]),
        "init" => local("InitFailure").with_superclasses([initialization]),
        "init-caused" => local("InitFailure")
            .with_superclasses([initialization])
            .with_cause(Thrown::illegal_state("cause")),
        "error" => of("java.lang.Error"),
        "assertion" => of("java.lang.AssertionError").with_superclasses(["java.lang.Error"]),
        "user-error" => local("UserError").with_superclasses(["java.lang.Error"]),
        "bare" => local("BareFailure").with_superclasses(["java.lang.Throwable"]),
        "quiet" => local("QuietFailure").with_superclasses([
            "scala.util.control.NoStackTrace",
            "java.lang.RuntimeException",
        ]),
        "interrupted" => of("java.lang.InterruptedException"),
        "interrupted-silent" => Thrown::new("java.lang.InterruptedException", None),
        "interrupted-sub" => {
            local("LocalInterrupt").with_superclasses(["java.lang.InterruptedException"])
        }
        other => panic!("unknown throwable kind {other}"),
    }
}

/// `interrupt-in: [moment, ..]` of a behaviour or its supervisor: that moment throws `InterruptedException(moment)`.
fn interrupt_in(moments: &[String], moment: &str) -> Result<(), Failure> {
    if moments.iter().any(|listed| listed == moment) {
        return Err(thrown_class("interrupted", moment).raised());
    }
    Ok(())
}

fn moments_of(v: &Value) -> Vec<String> {
    v.get("interrupt-in")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// Everything the actors record, shared with the harness thread.
#[derive(Default)]
struct Ctx {
    events: Mutex<HashMap<String, Vec<Event>>>,
    order: Mutex<Vec<String>>,
    refs: Mutex<HashMap<String, ActorRef>>,
    /// "label:pre-start", "label:post-stop", "label:terminated:<is>" in global order
    life: Mutex<Vec<String>>,
    /// command id -> rendered result fields
    results: Mutex<HashMap<u64, String>>,
    cmd_ids: AtomicU64,
    gate_open: Mutex<bool>,
    gate_cv: Condvar,
    /// named holds a supervisor's decider waits on (`supervisor.hold`)
    holds: Mutex<HashMap<String, Hold>>,
    /// labels whose `postRestart` already threw (`throw-in-post-restart: "once"`)
    failed_post_restart: Mutex<HashSet<String>>,
    /// labels whose `preStart` already threw (`throw-in-prestart: "once"`)
    failed_pre_start: Mutex<HashSet<String>>,
    /// `supervisor_strategy` calls per label
    strategy_calls: Mutex<HashMap<String, u64>>,
    /// the creation `spawn-held` holds
    held: Arc<Held>,
    /// how many times each label decided about each message
    decisions: Mutex<HashMap<(String, String), usize>>,
    /// selections kept by `selection-text` for `selection-compare`
    selections: Mutex<HashMap<String, ActorSelection>>,
}

impl Ctx {
    /// A decider entry `"resume|restart"` answers in turns, the last one from then on.
    fn turn<'a>(&self, label: &str, message: &str, turns: &'a str) -> &'a str {
        let mut decisions = self.decisions.lock().unwrap();
        let taken = decisions
            .entry((label.to_owned(), message.to_owned()))
            .or_default();
        let names: Vec<&str> = turns.split('|').collect();
        let name = names[(*taken).min(names.len() - 1)];
        *taken += 1;
        name
    }

    fn add(&self, label: &str, e: Event) {
        self.events
            .lock()
            .unwrap()
            .entry(label.to_string())
            .or_default()
            .push(e);
    }

    fn of(&self, label: &str) -> Vec<Event> {
        self.events
            .lock()
            .unwrap()
            .get(label)
            .cloned()
            .unwrap_or_default()
    }

    /// The label (alphabetically first) of a registered ref equal to `r` (same path and uid).
    fn label_of(&self, r: &ActorRef) -> Option<String> {
        let refs = self.refs.lock().unwrap();
        refs.iter()
            .filter(|(_, v)| *v == r)
            .map(|(k, _)| k.clone())
            .min()
    }

    fn hold(&self, name: &str) -> Hold {
        self.holds
            .lock()
            .unwrap()
            .entry(name.to_string())
            .or_default()
            .clone()
    }

    fn open_hold(&self, name: &str) {
        let gate = self.hold(name);
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
    }

    /// Waits (at most 30 s) until the hold is opened.
    fn await_hold(&self, name: &str) {
        let gate = self.hold(name);
        let open = gate.0.lock().unwrap();
        drop(
            gate.1
                .wait_timeout_while(open, Duration::from_secs(30), |o| !*o)
                .unwrap(),
        );
    }

    fn life(&self, e: String) {
        self.life.lock().unwrap().push(e);
    }

    fn release(&self) {
        *self.gate_open.lock().unwrap() = true;
        self.gate_cv.notify_all();
    }

    fn wait_gate(&self) {
        let g = self.gate_open.lock().unwrap();
        drop(self.gate_cv.wait_while(g, |open| !*open).unwrap());
    }
}

fn text(m: &AnyMessage) -> Option<String> {
    m.downcast_ref::<String>().cloned()
}

fn path_str(r: &ActorRef) -> String {
    r.path().to_string()
}

/// An actor that does nothing (slice 2a).
struct Noop;
impl Actor for Noop {}

/// The behaviour config of a scripted actor (`{"kind": "echo", ...}`).
#[derive(Clone)]
struct Behavior {
    kind: String,
    handles: Option<Vec<String>>,
    to: Option<String>,
    /// `select-forward`: the selection every message is forwarded to
    path: Option<String>,
    msg: Option<String>,
    prefix: Option<String>,
    count: i64,
    post_stop_spawn: Option<String>,
    /// `post-stop-children: true`: `postStop` records the children it still sees
    post_stop_children: bool,
    throw_on: Vec<String>,
    /// `throw-class: {<message>: <kind>}`: the message throws the throwable of that kind ([`thrown_class`])
    throw_class: HashMap<String, String>,
    /// `supervisor: {"max": n, "log-decisions": bool, "decider": {<exception message>: "resume"|"restart"|"stop"|"escalate"}}`
    supervisor: Option<SupervisorCfg>,
    /// `throw-in-prestart`: what `preStart` throws, `true` or the shape of its cause chain
    throw_in_prestart: Option<Thrown>,
    /// `throw-in-prestart: "once"`: only the first `preStart` of the label throws
    throw_in_first_prestart: bool,
    /// `spawn-in-prestart: name`: a child made by `preStart`, before it can fail
    spawn_in_prestart: Option<String>,
    /// `receive-timeout: {<moment>: ms | [ms, ...]}`: sets each in turn, 0 turning it off (the moments: see Scenario.java)
    receive_timeout: HashMap<String, Vec<u64>>,
    /// `throw-in-post-restart`: `postRestart` records its event and then throws IllegalStateException("post-restart")
    throw_in_post_restart: bool,
    /// `throw-in-post-restart: "once"`: only the first `postRestart` of the label throws
    throw_in_first_post_restart: bool,
    /// `keep-children`: `preRestart` only records its event (neither stops the children nor runs `postStop`)
    keep_children: bool,
    /// `log-sender`: the lifecycle hooks also record `sender()`
    log_sender: bool,
    /// `default-pre-restart`: the actor does not override `preRestart` (see `DefaultPreRestart`)
    default_pre_restart: bool,
    /// `stop-without-unwatch`: `preRestart` stops the children and runs `postStop` without `unwatch`, unlike the default
    stop_without_unwatch: bool,
    /// `pre-restart-throws: <message or null>`: `preRestart` fails before its default part
    pre_restart_throws: Option<Option<String>>,
    /// `post-stop-throws: <message or null>`: `postStop` records its event and then fails
    post_stop_throws: Option<Option<String>>,
    /// `post-stop-reply: message`: `postStop` sends it to `sender()`
    post_stop_reply: Option<String>,
    /// `post-stop-gate`: `postStop` waits for the harness `release` after recording its event
    post_stop_gate: bool,
    /// `throw-after-gate`: the `gate` message fails once the harness releases it
    throw_after_gate: bool,
    /// `constructor-fails-from: n`: the actor factory throws IllegalStateException("ctor") from the n-th instance on
    constructor_fails_from: Option<u64>,
    /// `constructor-fails: [n, ..]`: those instances throw it, after everything else their constructor did
    constructor_fails: Vec<u64>,
    /// `spawn-in-constructor: [{"name"?, "as", "behavior", "watch"?}]`: the children the constructor makes
    spawn_in_constructor: Vec<Value>,
    /// `log-constructor`: records what the context answers in the constructor
    log_constructor: bool,
    /// `spawn-in-pre-restart`: the same specs, made by `preRestart` before its default part
    spawn_in_pre_restart: Vec<Value>,
    ignore_terminated: bool,
    numbered: bool,
    /// `log-generation`: the lifecycle hooks also record the instance, 0 for the first
    log_generation: bool,
    /// `pre-restart-forward`: `preRestart` sends the message being processed to its own actor
    pre_restart_forward: bool,
    /// `pre-restart-reply: message`: `preRestart` sends it to `sender()`
    pre_restart_reply: Option<String>,
    /// `pre-restart-hold: name`: `preRestart` waits for that hold
    pre_restart_hold: Option<String>,
    /// `post-restart-without-pre-start`: `postRestart` only records its event
    post_restart_without_pre_start: bool,
    /// `same-instance`: the factory hands out the instance it made the first time (see `SameInstance`)
    same_instance: bool,
    /// `interrupt-in`: the constructor and hooks that throw ([`interrupt_in`])
    interrupt_in: Vec<String>,
    /// `mark: "<subscriber>"`: that subscriber is told where the actor is (see `Scripted::mark`)
    mark: Option<String>,
    /// `stop-and-await: {"msg", "child", "hold"}`: that message first stops the child and waits for the hold
    stop_and_await: Option<[String; 3]>,
    /// `stop-and-await.after`: a hold to wait for before stopping the child
    stop_after: Option<String>,
    /// `open-hold-on-terminated: gate`
    open_hold_on_terminated: Option<String>,
}

/// Which thread of the dispatcher ran the turn is not part of the report of an uncaught error: its number is printed as `N`.
fn without_thread_number(message: &str) -> String {
    match message
        .strip_prefix("Uncaught error from thread [")
        .and(message.strip_suffix(']'))
    {
        Some(open) => format!("{}N]", open.trim_end_matches(|c: char| c.is_ascii_digit())),
        None => message.to_owned(),
    }
}

/// A number or a list of numbers (milliseconds, instance numbers).
fn numbers_of(rule: &Value) -> Vec<u64> {
    match rule {
        Value::Number(ms) => vec![*ms as u64],
        Value::Array(many) => many.iter().flat_map(numbers_of).collect(),
        _ => Vec::new(),
    }
}

/// A command the harness asks an actor to run inside its own context (`do` op).
struct Cmd {
    id: u64,
    spec: Value,
}

impl Behavior {
    fn parse(v: &Value) -> Behavior {
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        Behavior {
            kind: s("kind").unwrap_or_else(|| "log".into()),
            handles: v
                .get("handles")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).collect()),
            to: s("to"),
            path: s("path"),
            msg: s("msg"),
            prefix: s("prefix"),
            post_stop_spawn: s("post-stop-spawn"),
            post_stop_children: matches!(v.get("post-stop-children"), Some(Value::Bool(true))),
            throw_on: match v.get("throw-on") {
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
                Some(t) => t.as_str().into_iter().collect(),
                None => Vec::new(),
            },
            throw_class: match v.get("throw-class") {
                Some(Value::Object(o)) => o
                    .iter()
                    .filter_map(|(m, kind)| kind.as_str().map(|kind| (m.clone(), kind)))
                    .collect(),
                _ => HashMap::new(),
            },
            supervisor: v.get("supervisor").map(|sp| {
                let max = match sp.get("max") {
                    Some(Value::Number(n)) => *n as i32,
                    _ => -1,
                };
                let decider = match sp.get("decider") {
                    Some(Value::Object(o)) => o
                        .iter()
                        .filter_map(|(k, d)| d.as_str().map(|d| (k.clone(), d)))
                        .collect(),
                    _ => HashMap::new(),
                };
                let hold = sp.get("hold").and_then(Value::as_str);
                SupervisorCfg {
                    max,
                    decider,
                    log_decisions: matches!(sp.get("log-decisions"), Some(Value::Bool(true))),
                    log_payload: matches!(sp.get("log-payload"), Some(Value::Bool(true))),
                    hold,
                    all_for_one: sp.get("strategy").and_then(Value::as_str).as_deref()
                        == Some("all-for-one"),
                    decider_throws: matches!(sp.get("decider-throws"), Some(Value::Bool(true))),
                    logging: !matches!(sp.get("logging"), Some(Value::Bool(false))),
                    log_calls: matches!(sp.get("log-calls"), Some(Value::Bool(true))),
                    throw_on_call: match sp.get("throw-on-call") {
                        Some(Value::Number(n)) => Some(*n as u64),
                        _ => None,
                    },
                    matching: sp.get("match").and_then(Value::as_array).map(|pairs| {
                        pairs
                            .iter()
                            .filter_map(Value::as_array)
                            .filter_map(|pair| {
                                Some((pair.first()?.as_str()?, pair.get(1)?.as_str()?))
                            })
                            .collect()
                    }),
                    stopping: matches!(sp.get("stopping"), Some(Value::Bool(true))),
                    interrupt_in: moments_of(sp),
                }
            }),
            throw_in_prestart: v.get("throw-in-prestart").and_then(thrown_by_pre_start),
            throw_in_first_prestart: s("throw-in-prestart").as_deref() == Some("once"),
            spawn_in_prestart: s("spawn-in-prestart"),
            receive_timeout: match v.get("receive-timeout") {
                Some(Value::Object(rules)) => rules
                    .iter()
                    .map(|(moment, rule)| (moment.clone(), numbers_of(rule)))
                    .collect(),
                _ => HashMap::new(),
            },
            throw_in_post_restart: matches!(
                v.get("throw-in-post-restart"),
                Some(Value::Bool(true))
            ),
            throw_in_first_post_restart: v
                .get("throw-in-post-restart")
                .and_then(Value::as_str)
                .as_deref()
                == Some("once"),
            keep_children: matches!(v.get("keep-children"), Some(Value::Bool(true))),
            log_sender: matches!(v.get("log-sender"), Some(Value::Bool(true))),
            default_pre_restart: matches!(v.get("default-pre-restart"), Some(Value::Bool(true))),
            stop_without_unwatch: matches!(v.get("stop-without-unwatch"), Some(Value::Bool(true))),
            pre_restart_throws: v.get("pre-restart-throws").map(Value::as_str),
            post_stop_throws: v.get("post-stop-throws").map(Value::as_str),
            post_stop_reply: s("post-stop-reply"),
            post_stop_gate: matches!(v.get("post-stop-gate"), Some(Value::Bool(true))),
            throw_after_gate: matches!(v.get("throw-after-gate"), Some(Value::Bool(true))),
            constructor_fails_from: match v.get("constructor-fails-from") {
                Some(Value::Number(n)) => Some(*n as u64),
                _ => None,
            },
            constructor_fails: numbers_of(v.get("constructor-fails").unwrap_or(&Value::Null)),
            spawn_in_constructor: v
                .get("spawn-in-constructor")
                .and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .unwrap_or_default(),
            log_constructor: matches!(v.get("log-constructor"), Some(Value::Bool(true))),
            spawn_in_pre_restart: v
                .get("spawn-in-pre-restart")
                .and_then(Value::as_array)
                .map(<[Value]>::to_vec)
                .unwrap_or_default(),
            stop_and_await: v.get("stop-and-await").and_then(|spec| {
                let of = |key: &str| spec.get(key).and_then(Value::as_str);
                Some([of("msg")?, of("child")?, of("hold")?])
            }),
            stop_after: v
                .get("stop-and-await")
                .and_then(|spec| spec.get("after")?.as_str()),
            open_hold_on_terminated: s("open-hold-on-terminated"),
            ignore_terminated: matches!(v.get("ignore-terminated"), Some(Value::Bool(true))),
            numbered: matches!(v.get("numbered"), Some(Value::Bool(true))),
            log_generation: matches!(v.get("log-generation"), Some(Value::Bool(true))),
            pre_restart_forward: matches!(v.get("pre-restart-forward"), Some(Value::Bool(true))),
            pre_restart_reply: s("pre-restart-reply"),
            pre_restart_hold: s("pre-restart-hold"),
            post_restart_without_pre_start: matches!(
                v.get("post-restart-without-pre-start"),
                Some(Value::Bool(true))
            ),
            same_instance: matches!(v.get("same-instance"), Some(Value::Bool(true))),
            interrupt_in: moments_of(v),
            mark: s("mark"),
            count: match v.get("count") {
                Some(Value::Number(n)) => *n as i64,
                _ => 0,
            },
        }
    }
}

/// A scripted actor: records lifecycle and received messages, then acts according to its behaviour.
struct Scripted {
    label: String,
    cfg: Behavior,
    ctx: Arc<Ctx>,
    /// receives counted by this instance (a restart starts again at 0)
    received: u64,
    /// 0 for the first instance of this behaviour
    generation: u64,
}

/// `,"strategy":<class>` when a supervisor strategy is the `logClass` of an event, nothing for any other reporter.
fn strategy_of(o: &mut String, log_class: &str) {
    if log_class.ends_with("ForOneStrategy") {
        o.push_str(",\"strategy\":");
        js(o, log_class);
    }
}

/// `throw new IllegalStateException(message)`, where `message` may be null.
fn illegal_state(message: Option<&str>) -> Failure {
    Thrown::new("java.lang.IllegalStateException", message).raised()
}

fn thrown_by_pre_start(shape: &Value) -> Option<Thrown> {
    let init = || Thrown::illegal_state("init");
    Some(match shape {
        Value::Bool(true) => init(),
        _ => match shape.as_str()?.as_str() {
            "nested" => init().with_cause(Thrown::new(
                "java.lang.IllegalArgumentException",
                Some("root"),
            )),
            "invocation" => Thrown::new("java.lang.reflect.InvocationTargetException", None)
                .with_cause(Thrown::illegal_state("inner")),
            "no-message" => Thrown::new("java.lang.IllegalStateException", None),
            _ => return None,
        },
    })
}

fn reason_str(t: &Jvm) -> String {
    t.to_string()
}

/// The oracle's `payloadJson`: the data a runtime exception carries.
fn payload_json(ctx: &Ctx, thrown: &Jvm) -> String {
    let mut fields = String::new();
    let referred = |fields: &mut String, name: &str, of: &ActorRef| {
        fields.push_str(&format!(",\"{name}\":"));
        write_text(fields, &format!("{of:?}"));
        fields.push_str(",\"is\":");
        match ctx.label_of(of) {
            Some(label) => write_text(fields, &label),
            None => fields.push_str("null"),
        }
    };
    if let Some(dead) = thrown.dead() {
        referred(&mut fields, "dead", dead);
    }
    if let Some(actor) = thrown.actor() {
        referred(&mut fields, "actor", actor);
    }
    for (name, cause) in [
        ("originalCause", thrown.original_cause()),
        ("originalRestartCause", thrown.original_restart_cause()),
    ] {
        if let Some(cause) = cause {
            fields.push_str(&format!(",\"{name}\":"));
            write_text(&mut fields, &cause.to_string());
        }
    }
    fields
}

impl Scripted {
    /// Makes the children a list of specs describes (`spawnListed` of Scenario.java).
    fn spawn_listed(&self, c: &mut ActorContext, specs: &[Value]) -> Result<(), Failure> {
        for spec in specs {
            let field = |key: &str| spec.get(key).and_then(Value::as_str);
            let label = field("as").expect("a label");
            let props = props_for(&self.ctx, spec.get("behavior"), Some(label.clone()));
            let child = match field("name") {
                Some(name) => c.actor_of_named(props, &name),
                None => c.actor_of(props),
            };
            let child = child.map_err(|e| Thrown::new(e.class().java_name(), Some(e.message())))?;
            self.ctx.refs.lock().unwrap().insert(label, child.clone());
            if matches!(spec.get("watch"), Some(Value::Bool(true))) {
                c.watch(&child)?;
            }
        }
        Ok(())
    }

    /// What a constructor does with its context (`construct` of Scenario.java).
    fn construct(&self, c: &mut ActorContext) -> Result<(), Failure> {
        self.spawn_listed(c, &self.cfg.spawn_in_constructor)?;
        if self.cfg.log_constructor {
            let mut o = String::from("{\"ev\":\"constructed\",\"self\":");
            write_text(&mut o, &path_str(&c.self_ref()));
            o.push_str(",\"sender\":");
            write_text(&mut o, &path_str(&c.sender()));
            let mut children: Vec<String> = c.children().iter().map(path_str).collect();
            children.sort();
            o.push_str(",\"children\":[");
            for (i, child) in children.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                write_text(&mut o, child);
            }
            o.push_str("]}");
            self.ctx.add(&self.label, Event::Constructed(o));
        }
        self.apply_receive_timeout(c, "constructor");
        Ok(())
    }

    fn count_strategy_call(&self, record: bool, throw_on: Option<u64>) {
        let call = {
            let mut calls = self.ctx.strategy_calls.lock().unwrap();
            let call = calls.entry(self.label.clone()).or_default();
            *call += 1;
            *call
        };
        if record {
            self.ctx.add(&self.label, Event::Strategy);
        }
        if throw_on == Some(call) {
            Thrown::illegal_state("strategy").panic();
        }
    }

    fn apply_receive_timeout(&self, c: &mut ActorContext, moment: &str) {
        for &ms in self.cfg.receive_timeout.get(moment).into_iter().flatten() {
            c.set_receive_timeout((ms != 0).then(|| Duration::from_millis(ms)));
        }
    }

    fn logged_sender(&self, c: &ActorContext) -> String {
        let mut field = String::new();
        if self.cfg.log_sender {
            field.push_str(",\"sender\":");
            write_text(&mut field, &path_str(&c.sender()));
        }
        if self.cfg.log_generation {
            field.push_str(&format!(",\"generation\":{}", self.generation));
        }
        field
    }

    /// `mark: "<subscriber>"`: tells that subscriber where the actor is, so that its debug events can be placed between the
    /// hooks (both are sent by the thread that runs the actor).
    fn mark(&self, at: &str) {
        if let Some(to) = &self.cfg.mark {
            let subscriber = self.ctx.refs.lock().unwrap()[to].clone();
            subscriber.tell(format!("{}:{at}", self.label), None);
        }
    }
}

/// `debug` channel: the published `DebugEvent`s of the lifecycle texts that name no actor, of `source` only when one is given,
/// and the marks of scripted actors.
struct DebugCollector {
    label: String,
    ctx: Arc<Ctx>,
    source: Option<String>,
}

impl Actor for DebugCollector {
    fn receive(&mut self, _c: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        const TEXTS: [&str; 4] = ["restarting", "restarted", "stopping", "stopped"];
        let mut o = String::new();
        if let Some(d) = msg.downcast_ref::<DebugEvent>() {
            let of_source = self.source.as_ref().is_none_or(|s| *s == d.log_source);
            if !of_source || !TEXTS.contains(&d.message.as_str()) {
                return Ok(Handled::Yes);
            }
            o.push_str("{\"ev\":\"debug\",\"source\":");
            js(&mut o, &d.log_source);
            o.push_str(",\"message\":");
            js(&mut o, &d.message);
            let of_actor_class = d.log_class == std::any::type_name::<Scripted>();
            o.push_str(&format!(",\"ofActorClass\":{of_actor_class}}}"));
        } else if let Some(mark) = msg.downcast_ref::<String>() {
            o.push_str("{\"ev\":\"mark\",\"at\":");
            js(&mut o, mark);
            o.push('}');
        } else {
            return Ok(Handled::No);
        }
        // `Event::Error` carries any event already rendered
        self.ctx.add(&self.label, Event::Error(o));
        Ok(Handled::Yes)
    }
}

impl Actor for Scripted {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.ctx.add(&self.label, Event::PreStart);
        self.ctx.life(format!("{}:pre-start", self.label));
        if let Some(name) = &self.cfg.spawn_in_prestart {
            c.actor_of_named(Props::new(|| Noop), name).unwrap();
        }
        self.apply_receive_timeout(c, "pre-start");
        interrupt_in(&self.cfg.interrupt_in, "pre-start")?;
        let first = self.cfg.throw_in_first_prestart;
        if first && (self.ctx.failed_pre_start.lock().unwrap()).insert(self.label.clone()) {
            self.apply_receive_timeout(c, "failing-pre-start");
            return Err(Thrown::illegal_state("init").raised());
        }
        if let Some(thrown) = &self.cfg.throw_in_prestart {
            return Err(thrown.clone().raised());
        }
        Ok(())
    }

    fn supervisor_strategy(&self) -> SupervisorStrategy {
        match &self.cfg.supervisor {
            None => OneForOneStrategy::new(-1, jvm_view::default_decider).into(),
            Some(SupervisorCfg {
                max,
                decider,
                log_decisions: log,
                log_payload,
                hold,
                all_for_one,
                decider_throws,
                logging,
                log_calls,
                throw_on_call,
                matching,
                stopping,
                interrupt_in: interrupted,
            }) => {
                self.count_strategy_call(*log_calls, *throw_on_call);
                if *stopping {
                    return OneForOneStrategy::stopping_strategy().into();
                }
                let matching = matching.clone();
                let logging = *logging;
                let decider_throws = *decider_throws;
                let interrupted = interrupted.clone();
                let log_payload = *log_payload;
                let (decider, log, ctx, label, hold) = (
                    decider.clone(),
                    *log,
                    self.ctx.clone(),
                    self.label.clone(),
                    hold.clone(),
                );
                let decide = move |failure: &Failure| {
                    let e = &Jvm::of(failure);
                    if decider_throws {
                        Thrown::illegal_state("decider").panic();
                    }
                    if interrupt_in(&interrupted, "decider").is_err() {
                        thrown_class("interrupted", "decider").panic();
                    }
                    let chosen = match &matching {
                        // an empty list escalates everything (`AllForOneStrategy()(List())`)
                        Some(pairs) => pairs
                            .iter()
                            .find(|(class, _)| e.is_a(class))
                            .and_then(|(_, name)| directive_named(name))
                            .unwrap_or(Directive::Escalate),
                        None => e
                            .message()
                            .and_then(|m| Some((m, decider.get(m)?)))
                            .and_then(|(m, turns)| directive_named(ctx.turn(&label, m, turns)))
                            .unwrap_or_else(|| jvm_view::default_decider(failure)),
                    };
                    if log {
                        ctx.add(
                            &label,
                            Event::Decide {
                                cause: reason_str(e),
                                directive: format!("{chosen:?}"),
                                payload: if log_payload {
                                    payload_json(&ctx, e)
                                } else {
                                    String::new()
                                },
                            },
                        );
                    }
                    if let Some(h) = &hold {
                        // the decision stays pending until the harness opens the hold
                        ctx.life(format!("{label}:holding"));
                        ctx.await_hold(h);
                    }
                    chosen
                };
                if *all_for_one {
                    AllForOneStrategy::new(*max, decide)
                        .with_logging_enabled(logging)
                        .into()
                } else {
                    OneForOneStrategy::new(*max, decide)
                        .with_logging_enabled(logging)
                        .into()
                }
            }
        }
    }

    fn pre_restart(
        &mut self,
        c: &mut ActorContext,
        reason: &Failure,
        message: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.mark("pre-restart");
        self.ctx.add(
            &self.label,
            Event::PreRestart {
                reason: reason_str(&Jvm::of(reason)),
                msg: message.map(msg_of),
                sender: self.logged_sender(c),
            },
        );
        self.ctx.life(format!("{}:pre-restart", self.label));
        interrupt_in(&self.cfg.interrupt_in, "pre-restart")?;
        if let Some(hold) = &self.cfg.pre_restart_hold {
            self.ctx.await_hold(hold);
        }
        if let Some(reply) = &self.cfg.pre_restart_reply {
            c.sender().tell(reply.clone(), Some(&c.self_ref()));
        }
        if let Some(message) = message
            && self.cfg.pre_restart_forward
        {
            let me = c.self_ref();
            me.tell_any(message.clone(), Some(me.clone()));
        }
        self.spawn_listed(c, &self.cfg.spawn_in_pre_restart)?;
        if self.cfg.keep_children {
            return Ok(());
        }
        if let Some(message) = &self.cfg.pre_restart_throws {
            return Err(illegal_state(message.as_deref()));
        }
        if self.cfg.stop_without_unwatch {
            for child in c.children() {
                c.stop(&child);
            }
            self.post_stop(c)?;
        } else {
            default_pre_restart(self, c, reason, message)?; // `super.preRestart`
        }
        Ok(())
    }

    fn post_restart(&mut self, c: &mut ActorContext, reason: &Failure) -> Result<(), Failure> {
        self.mark("post-restart");
        self.ctx.add(
            &self.label,
            Event::PostRestart {
                reason: reason_str(&Jvm::of(reason)),
                sender: self.logged_sender(c),
            },
        );
        self.ctx.life(format!("{}:post-restart", self.label));
        interrupt_in(&self.cfg.interrupt_in, "post-restart")?;
        let first = self.cfg.throw_in_first_post_restart
            && self
                .ctx
                .failed_post_restart
                .lock()
                .unwrap()
                .insert(self.label.clone());
        if self.cfg.throw_in_post_restart || first {
            return Err(Thrown::illegal_state("post-restart").raised());
        }
        self.apply_receive_timeout(c, "restart");
        if !self.cfg.post_restart_without_pre_start {
            self.pre_start(c)?; // default postRestart
        }
        Ok(())
    }

    fn post_stop(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.mark("post-stop");
        let sender = self.logged_sender(c);
        self.ctx.add(&self.label, Event::PostStop { sender });
        self.ctx.life(format!("{}:post-stop", self.label));
        interrupt_in(&self.cfg.interrupt_in, "post-stop")?;
        if self.cfg.post_stop_gate {
            self.ctx.wait_gate();
        }
        if let Some(reply) = &self.cfg.post_stop_reply {
            let me = c.self_ref();
            c.sender().tell(reply.clone(), Some(&me));
        }
        if self.cfg.post_stop_children {
            let listing = Value::Object(vec![("c".into(), Value::Str("children".into()))]);
            let children = command(&self.ctx, c, &listing);
            self.ctx.add(&self.label, Event::PostStopChildren(children));
        }
        if let Some(n) = &self.cfg.post_stop_spawn {
            // creating a child while terminating
            let mut r = String::new();
            match c.actor_of_named(Props::new(|| Noop), n) {
                Ok(k) => {
                    r.push_str("\"ok\":true,");
                    ref_json(&mut r, &k);
                }
                Err(e) => err_json(&mut r, &e),
            }
            self.ctx.add(&self.label, Event::PostStopSpawn(r));
        }
        if let Some(message) = &self.cfg.post_stop_throws {
            return Err(illegal_state(message.as_deref()));
        }
        Ok(())
    }

    fn receive(&mut self, c: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(cmd) = msg.downcast_ref::<Cmd>() {
            let res = command(&self.ctx, c, &cmd.spec);
            self.ctx.results.lock().unwrap().insert(cmd.id, res);
            return Ok(Handled::Yes);
        }
        if let Some(t) = msg.downcast_ref::<Terminated>() {
            if self.cfg.ignore_terminated {
                return Ok(Handled::No); // unhandled: DeathPactException
            }
            let is = self.ctx.label_of(&t.actor);
            self.ctx.add(
                &self.label,
                Event::Terminated {
                    actor: path_str(&t.actor),
                    is: is.clone(),
                    existence_confirmed: t.existence_confirmed,
                    address_terminated: t.address_terminated,
                    sender: path_str(&c.sender()),
                },
            );
            self.ctx.life(format!(
                "{}:terminated:{}",
                self.label,
                is.unwrap_or_else(|| "null".into())
            ));
            if let Some(hold) = &self.cfg.open_hold_on_terminated {
                self.ctx.open_hold(hold);
            }
            return Ok(Handled::Yes);
        }
        let m = text(msg);
        if let Some(h) = &self.cfg.handles {
            match &m {
                Some(t) if h.contains(t) => {}
                _ => return Ok(Handled::No),
            }
        }
        self.mark("received");
        let sender = c.sender();
        self.received += 1;
        let n = self.cfg.numbered.then_some(self.received);
        self.ctx.add(
            &self.label,
            Event::Received {
                msg: msg_of(msg),
                sender: path_str(&sender),
                n,
            },
        );
        self.ctx.order.lock().unwrap().push(format!(
            "{}:{}",
            self.label,
            m.clone().unwrap_or_default()
        ));
        // the child has terminated and is still listed: this turn is the one that would remove it
        if let Some([trigger, child, hold]) = &self.cfg.stop_and_await
            && m.as_ref() == Some(trigger)
        {
            let child = self.ctx.refs.lock().unwrap().get(child).cloned();
            if let Some(after) = &self.cfg.stop_after {
                self.ctx.await_hold(after); // `after`: first, wait for this hold
            }
            c.stop(&child.expect("stop-and-await names a known child"));
            self.ctx.await_hold(hold);
        }
        if msg.is::<ReceiveTimeout>() {
            self.apply_receive_timeout(c, "timeout");
        } else if let Some(text) = &m {
            self.apply_receive_timeout(c, text);
        }
        // `throw-on: "@timeout"` fails on a ReceiveTimeout
        if msg.is::<ReceiveTimeout>() && self.cfg.throw_on.iter().any(|t| t == "@timeout") {
            return Err(Thrown::illegal_state("timeout").raised());
        }
        if m.as_ref().is_some_and(|t| self.cfg.throw_on.contains(t)) {
            return Err(Thrown::illegal_state(m.as_deref().unwrap_or_default()).raised());
        }
        // `throw-on: "@failed"` fails on a `Failed` that arrives as a user message
        if msg.is::<Failed>() && self.cfg.throw_on.iter().any(|t| t == "@failed") {
            return Err(Thrown::illegal_state("failed").raised());
        }
        if let Some(text) = &m
            && let Some(kind) = self.cfg.throw_class.get(text)
        {
            return Err(thrown_class(kind, text).raised());
        }
        if self.cfg.kind == "select-forward" {
            let path = self.cfg.path.as_deref().expect("a path");
            let selection = c.actor_selection(path).expect("a path");
            selection.forward(msg.clone(), c);
        }
        let target = || {
            self.cfg
                .to
                .as_ref()
                .and_then(|l| self.ctx.refs.lock().unwrap().get(l).cloned())
        };
        match self.cfg.kind.as_str() {
            // two children named `msg` while one message is processed; the second creation fails the actor
            "spawn-twice" => {
                let name = self.cfg.msg.as_deref().expect("a name");
                for _ in 0..2 {
                    if let Err(e) = c.actor_of_named(Props::new(|| Noop), name) {
                        return Err(Thrown::new(e.class().java_name(), Some(e.message())).raised());
                    }
                }
            }
            "echo" => sender.tell_any(msg.clone(), Some(c.self_ref())),
            "forward" => {
                if let Some(t) = target() {
                    c.forward(&t, msg.clone());
                }
            }
            "stop-on" => {
                if m.is_some() && m == self.cfg.msg {
                    let me = c.self_ref();
                    c.stop(&me);
                }
            }
            "blast" => {
                if let Some(t) = target() {
                    let me = c.self_ref();
                    for i in 0..self.cfg.count {
                        t.tell(
                            format!("{}-{i}", self.cfg.prefix.clone().unwrap_or_default()),
                            Some(&me),
                        );
                    }
                }
            }
            "gate" if m.as_deref() == Some("block") => {
                self.ctx.wait_gate();
                if self.cfg.throw_after_gate {
                    return Err(Thrown::illegal_state("block").raised());
                }
            }
            _ => {}
        }
        Ok(Handled::Yes)
    }
}

/// A scripted actor that leaves `pre_restart` to the trait, so the runtime's own default runs.
struct DefaultPreRestart(Scripted);

impl Actor for DefaultPreRestart {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.0.pre_start(c)
    }
    fn post_restart(&mut self, c: &mut ActorContext, reason: &Failure) -> Result<(), Failure> {
        self.0.post_restart(c, reason)
    }
    fn post_stop(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        self.0.post_stop(c)
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.0.supervisor_strategy()
    }
    fn receive(&mut self, c: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        self.0.receive(c, msg)
    }
}

/// One instance handed out by every call of the factory. A Rust factory returns its actor by value, so the instance is shared behind a
/// handle. A `receive` that throws poisons the lock, which means nothing here.
#[derive(Clone)]
struct SameInstance(Arc<Mutex<Scripted>>);

impl SameInstance {
    fn get(&self) -> MutexGuard<'_, Scripted> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[rustfmt::skip] // one delegation per line
impl Actor for SameInstance {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> { self.get().pre_start(c) }
    fn pre_restart(&mut self, c: &mut ActorContext, r: &Failure, m: Option<&AnyMessage>) -> Result<(), Failure> { self.get().pre_restart(c, r, m) }
    fn post_restart(&mut self, c: &mut ActorContext, r: &Failure) -> Result<(), Failure> { self.get().post_restart(c, r) }
    fn post_stop(&mut self, c: &mut ActorContext) -> Result<(), Failure> { self.get().post_stop(c) }
    fn supervisor_strategy(&self) -> SupervisorStrategy { self.get().supervisor_strategy() }
    fn receive(&mut self, c: &mut ActorContext, m: &AnyMessage) -> Result<Handled, Failure> { self.get().receive(c, m) }
}

fn props_for(ctx: &Arc<Ctx>, behavior: Option<&Value>, label: Option<String>) -> Props {
    match behavior {
        None => Props::new(|| Noop),
        Some(b) => {
            let (cfg, ctx2, l) = (
                Behavior::parse(b),
                ctx.clone(),
                label.unwrap_or_else(|| "_".into()),
            );
            let instances = AtomicU64::new(0);
            let default_pre_restart = cfg.default_pre_restart;
            let same_instance = cfg.same_instance;
            let scripted = move |c: &mut ActorContext| -> Result<Scripted, Failure> {
                let instance = instances.fetch_add(1, Ordering::SeqCst) + 1;
                let actor = Scripted {
                    label: l.clone(),
                    cfg: cfg.clone(),
                    ctx: ctx2.clone(),
                    received: 0,
                    generation: instance - 1,
                };
                actor.construct(c)?;
                interrupt_in(&cfg.interrupt_in, "constructor")?;
                let from = cfg.constructor_fails_from;
                if from.is_some_and(|from| instance >= from)
                    || cfg.constructor_fails.contains(&instance)
                {
                    return Err(Thrown::illegal_state("ctor").into());
                }
                Ok(actor)
            };
            if same_instance {
                let kept = OnceLock::new();
                Props::try_new(move |c| {
                    if kept.get().is_none() {
                        let made = SameInstance(Arc::new(Mutex::new(scripted(c)?)));
                        return Ok(kept.get_or_init(|| made).clone());
                    }
                    Ok(kept.get().expect("made before").clone())
                })
            } else if default_pre_restart {
                Props::try_new(move |c| Ok(DefaultPreRestart(scripted(c)?)))
            } else {
                Props::try_new(scripted)
            }
        }
    }
}

/// A user message type that extends `DeadLetterSuppression` (`{"suppressed": name}`).
struct QuietMsg(String);

/// A user message type with value equality (`{"custom": name}`), for `watch-with`.
#[derive(PartialEq)]
struct WatchMsg(String);

fn watch_with(c: &mut ActorContext, target: &ActorRef, message: &Value) -> Result<(), WatchError> {
    match message {
        Value::Str(text) => c.watch_with(target, text.clone()),
        Value::Number(number) => c.watch_with(target, *number as i64),
        other => match other.get("custom").and_then(Value::as_str) {
            Some(name) => c.watch_with(target, WatchMsg(name)),
            None => c.watch_with(target, PoisonPill),
        },
    }
}

/// Renders `ok` or the exception of a refused `watch` / `watch-with`, as the oracle does.
fn registration(o: &mut String, sp: &Value, registered: Result<(), WatchError>) {
    let Err(refused) = registered else {
        o.push_str("\"ok\":true");
        return;
    };
    let thrown = Jvm::of_watch(&refused);
    o.push_str("\"ok\":false,\"exception\":");
    s(o, thrown.class());
    if sp.get("no-text").is_none() {
        o.push_str(",\"message\":");
        s(o, thrown.message().unwrap_or_default());
    }
}

/// Runs a `do` command inside the actor and renders the result fields.
fn command(ctx: &Arc<Ctx>, c: &mut ActorContext, sp: &Value) -> String {
    let mut o = String::new();
    let target = |k: &str| {
        sp.get(k)
            .and_then(Value::as_str)
            .and_then(|l| ctx.refs.lock().unwrap().get(&l).cloned())
    };
    let is_json = |o: &mut String, r: &ActorRef| match ctx.label_of(r) {
        Some(l) => {
            o.push_str(",\"is\":");
            s(o, &l);
        }
        None => o.push_str(",\"is\":null"),
    };
    match sp
        .get("c")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .as_str()
    {
        "spawn-child" => {
            let lbl = sp.get("as").and_then(Value::as_str);
            let props = props_for(ctx, sp.get("behavior"), lbl.clone());
            let res = match sp.get("name").and_then(Value::as_str) {
                Some(n) => c.actor_of_named(props, &n),
                None => c.actor_of(props),
            };
            match res {
                Ok(r) => {
                    o.push_str("\"ok\":true,");
                    ref_json(&mut o, &r);
                    if let Some(l) = lbl {
                        ctx.refs.lock().unwrap().insert(l, r);
                    }
                }
                Err(e) => err_json(&mut o, &e),
            }
        }
        "child" => match c.child(&sp.get("name").and_then(Value::as_str).unwrap_or_default()) {
            Some(r) => {
                o.push_str("\"ok\":true,\"found\":true,");
                ref_json(&mut o, &r);
                is_json(&mut o, &r);
            }
            None => o.push_str("\"ok\":true,\"found\":false"),
        },
        // several commands in one turn: nothing else is processed between them
        "in-turn" => {
            let results: Vec<String> = sp
                .get("cmds")
                .and_then(Value::as_array)
                .expect("cmds")
                .iter()
                .map(|cmd| format!("{{{}}}", command(ctx, c, cmd)))
                .collect();
            o.push_str(&format!("\"ok\":true,\"results\":[{}]", results.join(",")));
        }
        "await-terminated" => {
            let subject = target("target").expect("known ref");
            let terminated = wait_for(|| subject.is_terminated());
            o.push_str(&format!("\"ok\":true,\"terminated\":{terminated}"));
        }
        "children" => {
            let mut ps: Vec<String> = c.children().iter().map(path_str).collect();
            if !matches!(sp.get("unsorted"), Some(Value::Bool(true))) {
                ps.sort();
            }
            o.push_str("\"ok\":true,\"children\":[");
            for (i, p) in ps.iter().enumerate() {
                if i > 0 {
                    o.push(',');
                }
                s(&mut o, p);
            }
            o.push(']');
        }
        "watch" => {
            let subject = target("target").expect("known ref");
            registration(&mut o, sp, c.watch(&subject));
        }
        "watch-with" => {
            let subject = target("target").expect("known ref");
            let message = sp.get("msg").expect("a message");
            registration(&mut o, sp, watch_with(c, &subject, message));
        }
        "unwatch" => {
            c.unwatch(&target("target").expect("known ref"));
            o.push_str("\"ok\":true");
        }
        "stop" => {
            c.stop(&target("target").expect("known ref"));
            o.push_str("\"ok\":true");
        }
        // the string forms of `context.actorSelection(path)`
        "selection-text" => {
            let path = sp.get("path").and_then(Value::as_str).expect("a path");
            o.push_str(&selection_text(ctx, sp, c.actor_selection(&path)));
        }
        "select" => {
            let path = sp.get("path").and_then(Value::as_str).expect("a path");
            let msg = message(sp.get("msg").expect("a message")).expect("a known message");
            match c.actor_selection(&path) {
                Ok(selection) => match selection.try_tell_any(msg, Some(c.self_ref())) {
                    Ok(()) => o.push_str("\"ok\":true"),
                    Err(error) => number_format_json(&mut o, &error),
                },
                Err(error) => number_format_json(&mut o, &error),
            }
        }
        other => o.push_str(&format!(
            "\"ok\":false,\"error\":\"unknown command {other}\""
        )),
    }
    o
}

/// Subscribed to the event stream; records dead letters, unhandled messages and errors.
struct Collector {
    label: String,
    ctx: Arc<Ctx>,
    /// `errors` channel: only the errors whose message starts with this are recorded
    prefix: String,
    /// `errors` channel: an actor the collector also watches
    watch: Option<ActorRef>,
    /// `errors` channel: also record the `getCause` chain below the published cause
    causes: bool,
    /// `errors` channel: also the fields of [`payload_json`] for the published cause
    payload: bool,
    /// `log-text`: also the line `TestEventListener` logs for an unhandled message, which prints both refs' own text
    log_text: bool,
}

impl Actor for Collector {
    fn pre_start(&mut self, c: &mut ActorContext) -> Result<(), Failure> {
        if let Some(subject) = &self.watch {
            c.watch(subject)?;
        }
        Ok(())
    }

    fn receive(&mut self, _c: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(d) = msg.downcast_ref::<DeadLetter>() {
            self.ctx.add(
                &self.label,
                Event::DeadLetter {
                    msg: msg_of(&d.message),
                    sender: path_str(&d.sender),
                    recipient: path_str(&d.recipient),
                },
            );
            Ok(Handled::Yes)
        } else if let Some(d) = msg.downcast_ref::<SuppressedDeadLetter>() {
            self.ctx.add(
                &self.label,
                Event::SuppressedDeadLetter {
                    msg: msg_of(&d.message),
                    sender: path_str(&d.sender),
                    recipient: path_str(&d.recipient),
                },
            );
            Ok(Handled::Yes)
        } else if let Some(e) = msg.downcast_ref::<ErrorEvent>() {
            let message = jvm_view::message(e);
            let text = message.as_deref().unwrap_or("null");
            if text.starts_with(&self.prefix) {
                let mut o = String::from("{\"ev\":\"error\",\"source\":");
                js(&mut o, &e.log_source);
                o.push_str(",\"message\":");
                match &message {
                    Some(message) => js(&mut o, &without_thread_number(message)),
                    None => o.push_str("null"),
                }
                let of_actor_class = e.log_class == std::any::type_name::<Scripted>();
                o.push_str(&format!(",\"ofActorClass\":{of_actor_class},\"cause\":"));
                let thrown = jvm_view::cause(e);
                js(&mut o, thrown.class());
                if !thrown.class().ends_with("NoCause$") {
                    o.push_str(",\"causeText\":");
                    js(&mut o, &thrown.to_string());
                }
                if self.causes {
                    o.push_str(",\"causedBy\":[");
                    let mut next = thrown.cause();
                    while let Some(cause) = next {
                        js(&mut o, &cause.to_string());
                        next = cause.cause();
                        if next.is_some() {
                            o.push(',');
                        }
                    }
                    o.push(']');
                }
                if self.payload {
                    o.push_str(&payload_json(&self.ctx, &thrown));
                }
                strategy_of(&mut o, &e.log_class);
                o.push('}');
                self.ctx.add(&self.label, Event::Error(o));
            }
            Ok(Handled::Yes)
        } else if let Some(w) = msg.downcast_ref::<WarningEvent>() {
            let message = jvm_view::warning_message(w);
            let text = message.as_deref().unwrap_or("null");
            if text.starts_with(&self.prefix) {
                let mut o = String::from("{\"ev\":\"warning\",\"source\":");
                js(&mut o, &w.log_source);
                o.push_str(",\"message\":");
                match &message {
                    Some(message) => js(&mut o, message),
                    None => o.push_str("null"),
                }
                strategy_of(&mut o, &w.log_class);
                o.push('}');
                self.ctx.add(&self.label, Event::Error(o));
            }
            Ok(Handled::Yes)
        } else if let Some(t) = msg.downcast_ref::<Terminated>() {
            let actor = path_str(&t.actor); // a path of this system: nothing to escape
            let o = format!("{{\"ev\":\"watched-terminated\",\"actor\":\"{actor}\"}}");
            self.ctx.add(&self.label, Event::Error(o));
            Ok(Handled::Yes)
        } else if let Some(u) = msg.downcast_ref::<UnhandledMessage>() {
            let mut event = Event::Unhandled {
                msg: msg_of(&u.message),
                sender: path_str(&u.sender),
                recipient: path_str(&u.recipient),
            };
            if self.log_text {
                let mut o = event.json();
                o.pop();
                let message = u.message.downcast_ref::<String>().expect("a text message");
                o.push_str(",\"text\":");
                js(
                    &mut o,
                    &format!("unhandled message from {:?}: {message}", u.sender),
                );
                o.push_str(",\"recipientRef\":");
                js(&mut o, &format!("{:?}", u.recipient));
                o.push('}');
                event = Event::Error(o);
            }
            self.ctx.add(&self.label, event);
            Ok(Handled::Yes)
        } else {
            Ok(Handled::No)
        }
    }
}

fn s(out: &mut String, t: &str) {
    write_text(out, t);
}

fn js(out: &mut String, t: &str) {
    write_text(out, t);
}

fn err_json(out: &mut String, e: &ActorError) {
    out.push_str("\"ok\":false,\"exception\":");
    s(out, e.class().java_name());
    out.push_str(",\"message\":");
    write_str(out, &e.message_utf16());
}

fn number_format_json(out: &mut String, e: &NumberFormatError) {
    out.push_str("\"ok\":false,\"exception\":");
    s(out, "java.lang.NumberFormatException");
    out.push_str(",\"message\":");
    write_str(out, &e.message_utf16());
}

fn ref_json(out: &mut String, r: &ActorRef) {
    let p = r.path();
    out.push_str("\"path\":");
    js(out, &p.to_string());
    out.push_str(",\"name\":");
    js(out, p.name());
    out.push_str(",\"parent\":");
    js(out, &p.parent().to_string());
    out.push_str(&format!(",\"hasUid\":{}", p.uid() != 0));
}

/// Polls `cond` until it holds or the timeout elapses; returns whether it holds.
fn wait_for(cond: impl Fn() -> bool) -> bool {
    let end = Instant::now() + await_timeout();
    while !cond() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(2));
    }
    cond()
}

/// (sender, msg) of the string `received` events of an actor, in order.
fn received(ctx: &Ctx, label: &str) -> Vec<(String, String)> {
    ctx.of(label)
        .into_iter()
        .filter_map(|e| match e {
            Event::Received {
                msg: Msg::Text(m),
                sender,
                ..
            } => Some((sender, m)),
            _ => None,
        })
        .collect()
}

fn dead_letters_for(ctx: &Ctx, dl: &str, recipient: &str) -> Vec<String> {
    ctx.of(dl)
        .into_iter()
        .filter_map(|e| match e {
            Event::DeadLetter {
                msg: Msg::Text(m),
                recipient: r,
                ..
            } if r == recipient => Some(m),
            _ => None,
        })
        .collect()
}

const OUT_OF_DOMAIN: &str = "input outside the API domain: an interrupted creation, which Pekko does not repeat, has no native form (decision Q-X-65)";

/// `ie-create-restart` and `ie-create-resume`: a creation is interrupted and its supervisor answers with anything but a stop.
fn repeats_an_interrupted_creation(scenario: &Value) -> bool {
    fn any(value: &Value, found: &dyn Fn(&str, &Value) -> bool) -> bool {
        match value {
            Value::Object(fields) => fields.iter().any(|(k, v)| found(k, v) || any(v, found)),
            Value::Array(values) => values.iter().any(|v| any(v, found)),
            _ => false,
        }
    }
    let texts = |value: &Value| match value {
        Value::Array(values) => values.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    let interrupted = |key: &str, value: &Value| {
        let moments = texts(value);
        key == "interrupt-in"
            && moments
                .iter()
                .any(|m| m == "pre-start" || m == "constructor")
    };
    let repeated = |key: &str, value: &Value| {
        let Value::Array(pairs) = value else {
            return false;
        };
        key == "match"
            && pairs.iter().map(texts).any(|pair| {
                pair.len() == 2
                    && pair[0].ends_with(".ActorInitializationException")
                    && (pair[1] == "restart" || pair[1] == "resume")
            })
    };
    any(scenario, &interrupted) && any(scenario, &repeated)
}

/// Runs a scenario and returns the one-line JSON trace.
pub fn run(text: &str) -> Result<String, String> {
    let sc = parse_value(text)?;
    if repeats_an_interrupted_creation(&sc) {
        return Err(OUT_OF_DOMAIN.to_owned());
    }
    let name = sc
        .get("system")
        .and_then(Value::as_str)
        .ok_or("scenario needs a \"system\" name")?;
    let mut settings = Settings::default();
    if let Some(d) = sc.get("dispatcher") {
        let num = |k: &str| match d.get(k) {
            Some(Value::Number(n)) => Some(*n as usize),
            _ => None,
        };
        settings.parallelism = num("parallelism").unwrap_or(settings.parallelism);
        settings.throughput = num("throughput").unwrap_or(settings.throughput);
    }
    crate::guardian_strategies::register(&mut settings.supervisor_strategies);
    let held = Arc::<Held>::default();
    child_names::register(&mut settings, &held);
    if let Some(strategy) = sc.get("guardian-strategy").and_then(Value::as_str) {
        settings.guardian_supervisor_strategy = strategy.to_owned();
    }
    settings.debug_lifecycle = matches!(sc.get("debug-lifecycle"), Some(Value::Bool(true)));
    let mut out = String::from("{\"system\":");
    let system = match ActorSystem::create_with_settings(&name, settings) {
        Ok(sys) => sys,
        Err(e) => {
            out.push('{');
            err_json(&mut out, &e);
            out.push_str("},\"steps\":[]}");
            return Ok(out);
        }
    };
    system.event_stream().suppress_dead_letters_of::<QuietMsg>();
    out.push_str("{\"ok\":true,\"name\":");
    s(&mut out, system.name());
    out.push_str(",\"toString\":");
    s(&mut out, &system.to_string());
    for (key, path) in [
        ("root", system.root_path().to_string()),
        ("user", system.guardian().path().to_string()),
        (
            "systemGuardian",
            system.system_guardian().path().to_string(),
        ),
        ("deadLetters", system.dead_letters().path().to_string()),
    ] {
        out.push_str(&format!(",\"{key}\":"));
        js(&mut out, &path);
    }
    out.push_str("},\"steps\":[");

    let ctx = Arc::new(Ctx {
        held,
        ..Ctx::default()
    });
    let mut sent: HashMap<String, Vec<String>> = HashMap::new();
    let steps = sc
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("scenario needs \"steps\"")?;
    let mut failure = None;
    for (i, st) in steps.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if let Err(e) = step(&system, &ctx, &mut sent, st, &mut out) {
            failure = Some(e);
            break;
        }
    }
    // best-effort cleanup, like the oracle
    ctx.release();
    system.terminate().wait(await_timeout());
    if let Some(e) = failure {
        return Err(e);
    }
    out.push_str("]}");
    Ok(normalize_uids(out, &ctx.refs.lock().unwrap()))
}

/// The result fields of the string forms of a selection, which `keep` also stores under a name.
fn selection_text(
    ctx: &Ctx,
    st: &Value,
    selection: Result<ActorSelection, NumberFormatError>,
) -> String {
    let mut out = String::new();
    let selection = match selection {
        Ok(selection) => selection,
        Err(error) => {
            number_format_json(&mut out, &error);
            return out;
        }
    };
    out.push_str("\"ok\":true");
    for (field, text) in [
        ("toString", selection.to_string()),
        ("format", selection.to_serialization_format()),
        ("anchor", selection.anchor_path().to_string()),
        ("pathString", selection.path_string()),
    ] {
        out.push_str(&format!(",\"{field}\":"));
        write_text(&mut out, &text);
    }
    if let Some(keep) = st.get("keep").and_then(Value::as_str) {
        ctx.selections.lock().unwrap().insert(keep, selection);
    }
    out
}

/// The oracle's `normalizeUids`: uids are random, so the text of a ref the scenario knows, `Actor[path#<its uid>]`, or of a
/// selection anchored at it, `Anchor(path#<its uid>)`, shows `#uid` (`#uid:<label>` when several incarnations share the
/// path). A missing or foreign uid stays and diverges.
fn normalize_uids(mut out: String, refs: &HashMap<String, ActorRef>) -> String {
    let by_label: BTreeMap<&String, &ActorRef> = refs.iter().collect();
    for (label, r) in &by_label {
        let (path, uid) = (r.path().to_string(), r.path().uid());
        let reused = by_label
            .values()
            .any(|o| o.path() == r.path() && o.path().uid() != uid);
        let token = if reused {
            format!("uid:{label}")
        } else {
            "uid".to_owned()
        };
        if uid != 0 {
            for (open, close) in [("Actor[", ']'), ("Anchor(", ')')] {
                let printed = format!("{open}{path}#{uid}{close}");
                out = out.replace(&printed, &format!("{open}{path}#{token}{close}"));
            }
        }
    }
    out
}

fn lookup(system: &ActorSystem, ctx: &Ctx, label: &str) -> Option<ActorRef> {
    if label == "deadLetters" {
        Some(system.dead_letters())
    } else {
        ctx.refs.lock().unwrap().get(label).cloned()
    }
}

/// [`lookup`], with `user` for the user guardian.
fn ref_or_guardian(system: &ActorSystem, ctx: &Ctx, label: &str) -> Option<ActorRef> {
    if label == "user" {
        Some(system.guardian())
    } else {
        lookup(system, ctx, label)
    }
}

fn message(v: &Value) -> Result<AnyMessage, String> {
    if matches!(v, Value::Object(_))
        && v.get("special").and_then(Value::as_str).as_deref() == Some("PoisonPill")
    {
        return Ok(Arc::new(PoisonPill));
    }
    if matches!(v, Value::Object(_))
        && v.get("special").and_then(Value::as_str).as_deref() == Some("Kill")
    {
        return Ok(Arc::new(Kill));
    }
    if matches!(v, Value::Object(_))
        && v.get("special").and_then(Value::as_str).as_deref() == Some("Identify")
    {
        let correlation = v.get("id").and_then(Value::as_str);
        return Ok(Arc::new(Identify {
            message_id: Arc::new(correlation.ok_or("Identify needs an id")?),
        }));
    }
    if let Some(name) = v.get("suppressed").and_then(Value::as_str) {
        return Ok(Arc::new(QuietMsg(name.to_owned())));
    }
    Ok(Arc::new(v.as_str().ok_or(
        "message must be a string or {\"special\":\"PoisonPill\"}",
    )?))
}

/// Records that it started (`spawn-until-terminated`).
struct Flagged(Arc<AtomicBool>);
impl Actor for Flagged {
    fn pre_start(&mut self, _ctx: &mut ActorContext) -> Result<(), Failure> {
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

/// Holds the termination until a spawn was refused, at most 5 s (`spawn-until-terminated`).
struct Blocker {
    blocking: Arc<AtomicBool>,
    refused: Arc<AtomicBool>,
}
impl Actor for Blocker {
    fn pre_start(&mut self, _ctx: &mut ActorContext) -> Result<(), Failure> {
        self.blocking.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn post_stop(&mut self, _ctx: &mut ActorContext) -> Result<(), Failure> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.refused.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

/// `ActorSystemSpec.scala:300-326`: spawns without pause while a timer terminates the system; only invariants are printed.
/// A `Blocker` keeps the termination from finishing before a refusal is seen. `liveStarted` (`preStart` ran, not terminated) is
/// weaker than the spec's "not an `UnstartedCell`", which the public API does not tell; the in-crate test asserts that one.
fn spawn_until_terminated(
    system: &ActorSystem,
    after: Duration,
    out: &mut String,
) -> Result<(), String> {
    let spawn = || {
        let started = Arc::new(AtomicBool::new(false));
        let flag = started.clone();
        let actor = system.actor_of(Props::new(move || Flagged(flag.clone())))?;
        Ok::<_, ActorError>((actor, started))
    };
    let blocking = Arc::new(AtomicBool::new(false));
    let refused = Arc::new(AtomicBool::new(false));
    let blocker = {
        let (blocking, refused) = (blocking.clone(), refused.clone());
        Props::new(move || Blocker {
            blocking: blocking.clone(),
            refused: refused.clone(),
        })
    };
    system.actor_of(blocker).map_err(|e| e.to_string())?;
    if !wait_for(|| blocking.load(Ordering::SeqCst)) {
        return Err("the blocker did not start".into());
    }
    let (begin, limit) = (Instant::now(), Duration::from_secs(10));
    let timer = {
        let system = system.clone();
        std::thread::spawn(move || {
            std::thread::sleep(after);
            system.terminate();
        })
    };
    let mut created = Vec::new();
    let (mut failing, mut succeeded_after_failure) = (false, false);
    while !system.when_terminated().is_completed() && begin.elapsed() < limit {
        match spawn() {
            Ok(spawned) => {
                created.push(spawned);
                succeeded_after_failure |= failing;
                if created.len().is_multiple_of(1000) {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            Err(e) if e.class() == ErrorClass::IllegalState => {
                failing = true;
                refused.store(true, Ordering::SeqCst);
            }
            Err(e) => return Err(format!("unexpected spawn failure: {e}")),
        }
    }
    let in_time = system.when_terminated().is_completed() && begin.elapsed() < limit;
    let live_started = created
        .iter()
        .filter(|(actor, started)| started.load(Ordering::SeqCst) && !actor.is_terminated())
        .count();
    timer.join().map_err(|_| "the timer thread failed")?;
    out.push_str(&format!(
        ",\"ok\":true,\"created\":{},\"refused\":{failing},\"successAfterFailure\":{succeeded_after_failure},\"liveStarted\":{live_started},\"withinTenSeconds\":{in_time},\"late\":{{",
        !created.is_empty()
    ));
    match spawn() {
        Ok(_) => out.push_str("\"ok\":true"),
        Err(e) => err_json(out, &e),
    }
    out.push('}');
    Ok(())
}

fn step(
    system: &ActorSystem,
    ctx: &Arc<Ctx>,
    sent: &mut HashMap<String, Vec<String>>,
    st: &Value,
    out: &mut String,
) -> Result<(), String> {
    let op = st
        .get("op")
        .and_then(Value::as_str)
        .ok_or("step needs \"op\"")?;
    out.push_str("{\"op\":");
    s(out, &op);
    let label = |key: &str| st.get(key).and_then(Value::as_str);
    let num = |key: &str| match st.get(key) {
        Some(Value::Number(n)) => *n as i64,
        _ => 0,
    };
    let from = || label("from").and_then(|l| ctx.refs.lock().unwrap().get(&l).cloned());
    match op.as_str() {
        "spawn" => {
            let lbl = label("as");
            let props = props_for(ctx, st.get("behavior"), lbl.clone());
            let result = match st.get("name") {
                Some(Value::Null) => {
                    return Err("null actor names cannot be expressed in Rust".into());
                }
                Some(v) => {
                    system.actor_of_named(props, &v.as_str().ok_or("name must be a string")?)
                }
                None => system.actor_of(props),
            };
            match result {
                Ok(r) => {
                    out.push_str(",\"ok\":true,");
                    ref_json(out, &r);
                    if let Some(l) = lbl {
                        ctx.refs.lock().unwrap().insert(l, r);
                    }
                }
                Err(e) => {
                    out.push(',');
                    err_json(out, &e);
                }
            }
        }
        // a `DeadLetter` subscriber whose mailbox is `Hooked`
        "hooked-dead-letters" => {
            let mailbox = crate::hooked::HookedMailbox {
                nth: num("nth") as u32,
                refuses: label("then").as_deref() == Some("refuse"),
                to_b: system.actor_selection("/user/top/g/p/b").expect("a path"),
            };
            let props = Props::new(|| Noop).with_mailbox(mailbox);
            let r = system.actor_of(props).map_err(|e| e.to_string())?;
            system.event_stream().subscribe(&r, Channel::DeadLetter);
            out.push_str(",\"ok\":true");
        }
        // a `DeadLetter` subscriber whose mailbox is `Refusing`
        "refusing-dead-letters" => {
            let props = Props::new(|| Noop).with_mailbox(crate::refusing::RefusingMailbox);
            let r = system.actor_of(props).map_err(|e| e.to_string())?;
            system.event_stream().subscribe(&r, Channel::DeadLetter);
            out.push_str(",\"ok\":true");
        }
        "subscribe" if label("channel").as_deref() == Some("debug") => {
            let lbl = label("as").ok_or("subscribe needs as")?;
            let (c2, l2, source) = (ctx.clone(), lbl.clone(), label("source"));
            let r = system
                .actor_of(Props::new(move || DebugCollector {
                    label: l2.clone(),
                    ctx: c2.clone(),
                    source: source.clone(),
                }))
                .map_err(|e| e.to_string())?;
            ctx.refs.lock().unwrap().insert(lbl, r.clone());
            system.event_stream().subscribe(&r, Channel::Debug);
            out.push_str(",\"ok\":true");
        }
        "subscribe" => {
            let lbl = label("as").ok_or("subscribe needs as")?;
            let (c2, l2) = (ctx.clone(), lbl.clone());
            let prefix = label("prefix").unwrap_or_default();
            let watch = label("watch").and_then(|l| lookup(system, ctx, &l));
            let causes = matches!(st.get("causes"), Some(Value::Bool(true)));
            let log_text = matches!(st.get("log-text"), Some(Value::Bool(true)));
            let payload = matches!(st.get("payload"), Some(Value::Bool(true)));
            let r = system
                .actor_of(Props::new(move || Collector {
                    label: l2.clone(),
                    ctx: c2.clone(),
                    prefix: prefix.clone(),
                    watch: watch.clone(),
                    causes,
                    payload,
                    log_text,
                }))
                .map_err(|e| e.to_string())?;
            ctx.refs.lock().unwrap().insert(lbl, r.clone());
            if label("channel").as_deref() == Some("logs") {
                system.event_stream().subscribe(&r, Channel::Warning);
            }
            let channel = match label("channel").as_deref() {
                Some("dead-letters") => Channel::DeadLetter,
                Some("suppressed-dead-letters") => Channel::SuppressedDeadLetter,
                Some("all-dead-letters") => Channel::AllDeadLetters,
                Some("errors" | "logs") => Channel::Error,
                _ => Channel::UnhandledMessage,
            };
            system.event_stream().subscribe(&r, channel);
            out.push_str(",\"ok\":true");
        }
        "tell" => {
            let target = label("ref").ok_or("tell needs ref")?;
            let msg = message(st.get("msg").ok_or("tell needs msg")?)?;
            sent.entry(target.clone()).or_default();
            if let Some(t) = text(&msg) {
                sent.get_mut(&target).unwrap().push(t);
            }
            lookup(system, ctx, &target)
                .ok_or("unknown ref")?
                .tell_any(msg, from());
            out.push_str(",\"ok\":true");
        }
        "select" => {
            let mut path = label("path").ok_or("select needs path")?;
            // `uid-of` appends the uid of that actor, after a `#` in the path
            if let Some(of) = label("uid-of") {
                let actor = lookup(system, ctx, &of).ok_or("unknown ref")?;
                path.push_str(&actor.path().uid().to_string());
            }
            let msg = message(st.get("msg").ok_or("select needs msg")?)?;
            match system.actor_selection(&path) {
                Ok(selection) => match selection.try_tell_any(msg, from()) {
                    Ok(()) => out.push_str(",\"ok\":true"),
                    Err(error) => {
                        out.push(',');
                        number_format_json(out, &error);
                    }
                },
                Err(error) => {
                    out.push(',');
                    number_format_json(out, &error);
                }
            }
        }
        "tell-seq" => {
            let target = label("ref").ok_or("tell-seq needs ref")?;
            let r = lookup(system, ctx, &target).ok_or("unknown ref")?;
            let sender = from();
            let entry = sent.entry(target.clone()).or_default();
            for i in 0..num("count") {
                let m = format!("{}-{i}", label("prefix").unwrap_or_default());
                entry.push(m.clone());
                r.tell(m, sender.as_ref());
            }
            out.push_str(",\"ok\":true");
        }
        // tells an actor a `DeadLetter`, which the dead-letter mailbox of a stopped one drops
        "tell-dead-letter" => {
            let r = lookup(
                system,
                ctx,
                &label("ref").ok_or("tell-dead-letter needs ref")?,
            )
            .ok_or("unknown ref")?;
            let message = DeadLetter {
                message: Arc::new(String::from("wrapped")),
                sender: system.dead_letters(),
                recipient: system.dead_letters(),
            };
            r.tell_any(Arc::new(message), None);
            out.push_str(",\"ok\":true");
        }
        "spawn-held" => {
            let name = label("name").ok_or("spawn-held needs name")?;
            let held = child_names::spawn_held(system, &ctx.held, &name);
            out.push_str(&format!(",\"ok\":true,\"held\":{held}"));
        }
        "release-held" => match child_names::release_held(&ctx.held) {
            Ok(r) => {
                out.push_str(",\"ok\":true,");
                ref_json(out, &r);
            }
            Err(e) => {
                out.push(',');
                err_json(out, &e);
            }
        },
        // the name is `name`, or `prefix` followed by the round
        "spawn-concurrently" => {
            let (fixed, prefix) = (label("name"), label("prefix").unwrap_or_default());
            let name_of = |round| fixed.clone().unwrap_or_else(|| format!("{prefix}{round}"));
            let (threads, rounds) = (num("threads") as usize, num("rounds") as usize);
            let overlap = matches!(st.get("overlap"), Some(Value::Bool(true)));
            let did = child_names::spawn_concurrently(system, name_of, threads, rounds);
            out.push_str(&did.json_fields(rounds, overlap));
        }
        "release" => {
            ctx.release();
            out.push_str(",\"ok\":true");
        }
        "stop" => {
            let r =
                lookup(system, ctx, &label("ref").ok_or("stop needs ref")?).ok_or("unknown ref")?;
            system.stop(&r);
            out.push_str(",\"ok\":true");
        }
        "await-stopped" => {
            let r = lookup(system, ctx, &label("ref").ok_or("await-stopped needs ref")?)
                .ok_or("unknown ref")?;
            wait_for(|| r.is_terminated());
            out.push_str(&format!(
                ",\"ok\":true,\"terminated\":{}",
                r.is_terminated()
            ));
        }
        "terminate" => {
            system.terminate();
            out.push_str(",\"ok\":true");
        }
        "await-system-terminated" => match system.when_terminated().wait(await_timeout()) {
            Some(Err(failure)) => {
                return Err(format!("the system ended with a failure: {failure}"));
            }
            Some(Ok(t)) => {
                out.push_str(",\"ok\":true,\"actor\":");
                js(out, &t.actor.path().to_string());
                out.push_str(&format!(
                    ",\"existenceConfirmed\":{},\"addressTerminated\":{}",
                    t.existence_confirmed, t.address_terminated
                ));
            }
            None => return Err("timed out waiting for system termination".into()),
        },
        "spawn-until-terminated" => {
            spawn_until_terminated(system, Duration::from_millis(num("after-ms") as u64), out)?;
        }
        "await-events" => {
            let target = label("target").ok_or("await-events needs target")?;
            let n = num("count") as usize;
            let ok = wait_for(|| ctx.of(&target).len() >= n);
            let ev = ctx.of(&target);
            let mut shown: Vec<String> = ev.iter().take(n).map(Event::json).collect();
            if matches!(st.get("sorted"), Some(Value::Bool(true))) {
                shown.sort(); // events whose order is a race (two Terminated)
            }
            out.push_str(&format!(",\"ok\":{ok},\"events\":[{}]", shown.join(",")));
        }
        "open-hold" => {
            let h = label("hold").ok_or("open-hold needs hold")?;
            ctx.life(format!("hold-open:{h}"));
            ctx.open_hold(&h);
            out.push_str(",\"ok\":true");
        }
        "await-quiet" => {
            let target = label("target").ok_or("await-quiet needs target")?;
            let n = num("count") as usize;
            let end = Instant::now() + Duration::from_millis(num("ms") as u64);
            while ctx.of(&target).len() <= n && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(2));
            }
            let ev = ctx.of(&target);
            let shown: Vec<String> = ev.iter().take(n).map(Event::json).collect();
            out.push_str(&format!(
                ",\"ok\":true,\"quiet\":{},\"events\":[{}]",
                ev.len() <= n,
                shown.join(",")
            ));
        }
        "await-order" => {
            let n = num("count") as usize;
            let ok = wait_for(|| ctx.order.lock().unwrap().len() >= n);
            let ord = ctx.order.lock().unwrap().clone();
            let mut sb = String::new();
            for (i, o) in ord.iter().take(n).enumerate() {
                if i > 0 {
                    sb.push(',');
                }
                s(&mut sb, o);
            }
            out.push_str(&format!(",\"ok\":{ok},\"order\":[{sb}]"));
        }
        "await-received" => {
            let target = label("target").ok_or("await-received needs target")?;
            let total = num("total") as usize;
            let ok = wait_for(|| received(ctx, &target).len() >= total);
            let rcv: Vec<_> = received(ctx, &target).into_iter().take(total).collect();
            let mut per: BTreeMap<String, (i64, bool)> = BTreeMap::new();
            let mut seen = HashSet::new();
            let mut dup = false;
            for (sender, m) in &rcv {
                dup |= !seen.insert((sender.clone(), m.clone()));
                let p = per.entry(sender.clone()).or_insert((0, true));
                let idx: i64 = m
                    .rsplit('-')
                    .next()
                    .and_then(|x| x.parse().ok())
                    .ok_or("await-received needs prefix-<n> messages")?;
                if idx != p.0 {
                    p.1 = false;
                }
                p.0 += 1;
            }
            let mut sb = String::new();
            for (k, (count, in_order)) in &per {
                if !sb.is_empty() {
                    sb.push(',');
                }
                s(&mut sb, k);
                sb.push_str(&format!(":{{\"count\":{count},\"inOrder\":{in_order}}}"));
            }
            out.push_str(&format!(
                ",\"ok\":{ok},\"total\":{},\"duplicates\":{dup},\"senders\":{{{sb}}}",
                rcv.len()
            ));
        }
        "await-accounted" => {
            let target = label("target").ok_or("await-accounted needs target")?;
            let dl = label("dl").ok_or("await-accounted needs dl")?;
            let total = num("total") as usize;
            let recipient = path_str(&lookup(system, ctx, &target).ok_or("unknown ref")?);
            let ok = wait_for(|| {
                received(ctx, &target).len() + dead_letters_for(ctx, &dl, &recipient).len() >= total
            });
            let rcv: Vec<String> = received(ctx, &target).into_iter().map(|(_, m)| m).collect();
            let dls = dead_letters_for(ctx, &dl, &recipient);
            let sent_to = sent.get(&target).cloned().unwrap_or_default();
            let prefix = rcv.len() <= sent_to.len() && rcv[..] == sent_to[..rcv.len()];
            let mut rest: Vec<String> = sent_to
                .get(rcv.len().min(sent_to.len())..)
                .unwrap_or(&[])
                .to_vec();
            rest.sort();
            let mut dsorted = dls.clone();
            dsorted.sort();
            let counts = if matches!(st.get("counts"), Some(Value::Bool(true))) {
                format!(
                    ",\"receivedCount\":{},\"deadLetterCount\":{}",
                    rcv.len(),
                    dls.len()
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                ",\"ok\":{ok},\"receivedIsPrefixOfSent\":{prefix},\"deadLettersAreTheRest\":{},\"accounted\":{}{counts}",
                rest == dsorted,
                rcv.len() + dls.len() == total
            ));
        }
        "do" => {
            let target =
                lookup(system, ctx, &label("ref").ok_or("do needs ref")?).ok_or("unknown ref")?;
            let id = ctx.cmd_ids.fetch_add(1, Ordering::SeqCst) + 1;
            target.tell(
                Cmd {
                    id,
                    spec: st.get("cmd").cloned().ok_or("do needs cmd")?,
                },
                None,
            );
            if matches!(st.get("async"), Some(Value::Bool(true))) {
                out.push_str(",\"ok\":true,\"queued\":true"); // result is never read
            } else if wait_for(|| ctx.results.lock().unwrap().contains_key(&id)) {
                out.push(',');
                out.push_str(&ctx.results.lock().unwrap()[&id]);
            } else {
                out.push_str(",\"ok\":false,\"timeout\":true");
            }
        }
        "await-child-gone" => {
            let target = lookup(
                system,
                ctx,
                &label("ref").ok_or("await-child-gone needs ref")?,
            )
            .ok_or("unknown ref")?;
            let spec = Value::Object(vec![
                ("c".to_string(), Value::Str("child".to_string())),
                (
                    "name".to_string(),
                    st.get("name")
                        .cloned()
                        .ok_or("await-child-gone needs name")?,
                ),
            ]);
            let gone = wait_for(|| {
                let id = ctx.cmd_ids.fetch_add(1, Ordering::SeqCst) + 1;
                target.tell(
                    Cmd {
                        id,
                        spec: spec.clone(),
                    },
                    None,
                );
                wait_for(|| ctx.results.lock().unwrap().contains_key(&id));
                ctx.results
                    .lock()
                    .unwrap()
                    .get(&id)
                    .is_some_and(|r| r == "\"ok\":true,\"found\":false")
            });
            out.push_str(&format!(",\"ok\":true,\"gone\":{gone}"));
        }
        "events-now" => {
            let target = label("target").ok_or("events-now needs target")?;
            let shown: Vec<String> = ctx.of(&target).iter().map(Event::json).collect();
            out.push_str(&format!(",\"ok\":true,\"events\":[{}]", shown.join(",")));
        }
        "events-sorted" => {
            let target = label("target").ok_or("events-sorted needs target")?;
            let mut shown: Vec<String> = ctx.of(&target).iter().map(Event::json).collect();
            shown.sort();
            out.push_str(&format!(",\"ok\":true,\"events\":[{}]", shown.join(",")));
        }
        // `toString` of each ref
        "ref-text" => {
            let labels = st.get("refs").and_then(Value::as_array);
            let mut texts = Vec::new();
            for name in labels.ok_or("ref-text needs refs")? {
                let name = name.as_str().ok_or("a ref label")?;
                let actor = ref_or_guardian(system, ctx, &name).ok_or("unknown ref")?;
                let mut text = String::new();
                write_text(&mut text, &actor.to_string());
                texts.push(text);
            }
            out.push_str(&format!(",\"ok\":true,\"texts\":[{}]", texts.join(",")));
        }
        // `a.compareTo(b)`: uids are random, so for one path only whether the uid decided it is printed
        "ref-order" => {
            let pick = |key| ref_or_guardian(system, ctx, &label(key)?);
            let (a, b) = (
                pick("a").ok_or("unknown ref a")?,
                pick("b").ok_or("unknown ref b")?,
            );
            let path = a.path().pekko_compare(b.path()) as i8;
            let order = a.cmp(&b) as i8;
            let by_uid = a.path().uid().cmp(&b.path().uid()) as i8;
            out.push_str(&format!(
                ",\"ok\":true,\"path\":{path},\"byPath\":{},\"byUid\":{},\"equal\":{},\"refEqual\":{},\"reverse\":{}",
                path != 0 && order == path,
                path == 0 && order == by_uid,
                order == 0,
                a == b,
                b.cmp(&a) as i8 == -order,
            ));
        }
        // the string forms of `system.actorSelection(path)`
        "selection-text" => {
            let path = label("path").ok_or("selection-text needs path")?;
            out.push(',');
            out.push_str(&selection_text(ctx, st, system.actor_selection(&path)));
        }
        // `a.equals(b)` and whether the hash codes agree, of two kept selections
        "selection-compare" => {
            let kept = ctx.selections.lock().unwrap();
            let pick = |key| label(key).and_then(|name| kept.get(&name));
            let (a, b) = (
                pick("a").ok_or("unknown selection a")?,
                pick("b").ok_or("unknown selection b")?,
            );
            let hash = |selection: &ActorSelection| {
                let mut hasher = DefaultHasher::new();
                selection.hash(&mut hasher);
                hasher.finish()
            };
            out.push_str(&format!(
                ",\"ok\":true,\"equals\":{},\"sameHash\":{}",
                a == b,
                hash(a) == hash(b)
            ));
        }
        "compare-refs" => {
            let a = ctx
                .refs
                .lock()
                .unwrap()
                .get(&label("a").ok_or("compare-refs needs a")?)
                .cloned()
                .ok_or("unknown ref a")?;
            let b = ctx
                .refs
                .lock()
                .unwrap()
                .get(&label("b").ok_or("compare-refs needs b")?)
                .cloned()
                .ok_or("unknown ref b")?;
            let (pa, pb) = (a.path(), b.path());
            out.push_str(&format!(
                ",\"ok\":true,\"pathEqual\":{},\"refEqual\":{},\"uidEqual\":{},\"pathStringEqual\":{},\"aHasUid\":{},\"bHasUid\":{}",
                pa == pb,
                a == b,
                pa.uid() == pb.uid(),
                path_str(&a) == path_str(&b),
                pa.uid() != 0,
                pb.uid() != 0
            ));
        }
        "await-life" => {
            let n = num("count") as usize;
            let ok = wait_for(|| ctx.life.lock().unwrap().len() >= n);
            let snap = ctx.life.lock().unwrap().clone();
            let mut sorted = snap.clone();
            sorted.sort();
            let ev: Vec<String> = sorted
                .iter()
                .map(|e| {
                    let mut t = String::new();
                    s(&mut t, e);
                    t
                })
                .collect();
            let mut cs = Vec::new();
            if let Some(Value::Array(before)) = st.get("before") {
                for pr in before {
                    let names: Vec<String> = pr
                        .as_array()
                        .map(|a| a.iter().filter_map(Value::as_str).collect())
                        .unwrap_or_default();
                    let i = snap.iter().position(|e| *e == names[0]);
                    let j = snap.iter().position(|e| *e == names[1]);
                    cs.push(matches!((i, j), (Some(i), Some(j)) if i < j).to_string());
                }
            }
            out.push_str(&format!(
                ",\"ok\":{ok},\"events\":[{}],\"before\":[{}]",
                ev.join(","),
                cs.join(",")
            ));
        }
        other => return Err(format!("unknown op {other}")),
    }
    out.push('}');
    Ok(())
}
