// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! The `lifecycle` scenarios of behaviors and of what the context exposes, as `LifecycleOracle.java` drives them.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, CurrentReceive, Handled, Identify, PoisonPill, Props,
    default_around_receive, empty_behavior, ignoring_behavior,
};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, ErrorEvent, UnhandledMessage};

use crate::jvm_view::{self, Jvm};
use crate::lifecycle_cases::{Log, WAIT};

fn wait<T>(receiver: &Receiver<T>) -> Result<T, String> {
    receiver.recv_timeout(WAIT).map_err(|e| e.to_string())
}

fn spawn<A: Actor>(
    system: &ActorSystem,
    name: &str,
    make: impl Fn() -> A + Send + Sync + 'static,
) -> Result<ActorRef, String> {
    system
        .actor_of_named(Props::new(make), name)
        .map_err(|e| e.to_string())
}

/// Records what an event stream subscriber gets and says so.
struct Heard(Log, Sender<()>);

impl Actor for Heard {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(event) = msg.downcast_ref::<UnhandledMessage>() {
            let text = event.message.downcast_ref::<&str>().copied();
            self.0.line(format!("unhandled {}", text.unwrap_or("?")));
        } else if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            let source = error
                .log_source
                .find("/user/")
                .map_or(error.log_source.as_str(), |at| &error.log_source[at..]);
            let message = jvm_view::message(error);
            let message = message.as_deref().unwrap_or("null");
            self.0
                .line(format!("error source={source} message={message}"));
        }
        self.1.send(()).expect("the harness waits");
        Ok(Handled::Yes)
    }
}

fn subscribe(system: &ActorSystem, log: &Log, channel_of: Channel) -> Result<Receiver<()>, String> {
    let (heard, events) = channel();
    let log = log.clone();
    let listener = spawn(system, "heard", move || Heard(log.clone(), heard.clone()))?;
    system.event_stream().subscribe(&listener, channel_of);
    Ok(events)
}

/// Switches to the behavior a message names and records what its own `receive` gets.
struct Switching(Log);

impl Actor for Switching {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"empty") => ctx.become_behavior(empty_behavior::<Switching>),
            Some(&"ignore") => ctx.become_behavior(ignoring_behavior::<Switching>),
            Some(text) => self.0.line(format!("received {text}")),
            None => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

/// Tells `target` an `Identify` and reports the answer.
struct Asks(ActorRef, Sender<()>);

impl Actor for Asks {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let message_id: AnyMessage = Arc::new(1);
        self.0.tell(Identify { message_id }, Some(&ctx.self_ref()));
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.1.send(()).expect("the harness waits");
        Ok(Handled::Yes)
    }
}

/// What a behavior returns for a message is its `isDefinedAt`.
struct Defined(Log, Sender<()>);

impl Actor for Defined {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let message: AnyMessage = Arc::new("x");
        let empty = empty_behavior(self, ctx, &message)? == Handled::Yes;
        self.0.line(format!("empty isDefinedAt={empty}"));
        let ignoring = ignoring_behavior(self, ctx, &message)? == Handled::Yes;
        self.0.line(format!("ignoring isDefinedAt={ignoring}"));
        self.1.send(()).expect("the harness waits");
        Ok(())
    }
}

pub fn behaviors_handled(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let (asked, answered) = channel();
    let kept = log.clone();
    spawn(system, "defined", move || {
        Defined(kept.clone(), asked.clone())
    })?;
    wait(&answered)?;
    let events = subscribe(system, log, Channel::UnhandledMessage)?;
    let receiving = |name: &str| {
        let log = log.clone();
        spawn(system, name, move || Switching(log.clone()))
    };
    let emptied = receiving("emptied")?;
    for message in ["a", "empty", "b"] {
        emptied.tell(message, None);
    }
    wait(&events)?;
    let ignoring = receiving("ignoring")?;
    for message in ["ignore", "c", "empty"] {
        ignoring.tell(message, None);
    }
    let (answered, identity) = channel();
    spawn(system, "asks", move || {
        Asks(ignoring.clone(), answered.clone())
    })?;
    wait(&identity)?;
    emptied.tell("sentinel", None);
    wait(&events)
}

/// Watches a child, switches to the empty or the ignoring behavior and stops the child.
struct Watcher {
    log: Log,
    ignoring: bool,
    done: Sender<()>,
}

impl Actor for Watcher {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let log = self.log.clone();
        let props = Props::new(move || Switching(log.clone()));
        let kid = ctx.actor_of_named(props, "kid").expect("a free name");
        ctx.watch(&kid)?;
        if self.ignoring {
            ctx.become_behavior(ignoring_behavior::<Watcher>);
        } else {
            ctx.become_behavior(empty_behavior::<Watcher>);
        }
        ctx.stop(&kid);
        Ok(())
    }
    fn around_receive(
        &mut self,
        ctx: &mut ActorContext,
        receive: &CurrentReceive,
        msg: &AnyMessage,
    ) -> Result<(), Failure> {
        let Some(terminated) = msg.downcast_ref::<Terminated>() else {
            return default_around_receive(self, ctx, receive, msg);
        };
        let me = ctx.self_ref();
        let (me, kid) = (me.path().name(), terminated.actor.path().name());
        self.log.line(format!("{me} got Terminated of {kid}"));
        default_around_receive(self, ctx, receive, msg)?;
        self.log.line(format!("{me} went on"));
        self.done.send(()).expect("the harness waits");
        Ok(())
    }
}

struct Supervising {
    log: Log,
    failed: Sender<()>,
    done: Sender<()>,
}

impl Supervising {
    fn watcher(&self, ctx: &mut ActorContext, name: &str, ignoring: bool) {
        let (log, done) = (self.log.clone(), self.done.clone());
        let props = Props::new(move || Watcher {
            log: log.clone(),
            ignoring,
            done: done.clone(),
        });
        ctx.actor_of_named(props, name).expect("a free name");
    }
}

impl Actor for Supervising {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (log, failed) = (self.log.clone(), self.failed.clone());
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            log.line(format!("child failed {}", Jvm::of(cause).class()));
            failed.send(()).expect("the harness waits");
            Directive::Stop
        })
        .with_logging_enabled(false)
        .into()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.watcher(ctx, "empty", false);
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.downcast_ref::<&str>() != Some(&"ignoring") {
            return Ok(Handled::No);
        }
        self.watcher(ctx, "ignoring", true);
        Ok(Handled::Yes)
    }
}

pub fn behaviors_death_pact(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let (failed, failure) = channel();
    let (done, went_on) = channel();
    let log = log.clone();
    let parent = spawn(system, "parent", move || Supervising {
        log: log.clone(),
        failed: failed.clone(),
        done: done.clone(),
    })?;
    wait(&failure)?;
    parent.tell("ignoring", None);
    wait(&went_on)
}

struct FailingStop;

impl Actor for FailingStop {
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        throw(Throwable::illegal_state("hurrah"));
    }
}

/// Says when `target` terminated.
struct Watching(ActorRef, Sender<()>);

impl Actor for Watching {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.0)?;
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.1.send(()).expect("the harness waits");
        Ok(Handled::Yes)
    }
}

pub fn behaviors_post_stop(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let events = subscribe(system, log, Channel::Error)?;
    let failing = spawn(system, "failing", || FailingStop)?;
    failing.tell(PoisonPill, None);
    wait(&events)?;
    let (terminated, stopped) = channel();
    spawn(system, "watching", move || {
        Watching(failing.clone(), terminated.clone())
    })?;
    wait(&stopped)?;
    log.line("stopped=true");
    Ok(())
}

struct Reports(Log, Sender<()>);

impl Actor for Reports {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let me = ctx.self_ref();
        self.0.line(format!(
            "{} parent={} system={}",
            me.path().to_string_without_address(),
            ctx.parent().path().to_string_without_address(),
            ctx.system().name()
        ));
        let name = me.path().name().to_owned();
        if name == "first" {
            let props = ctx.props();
            let again = ctx.actor_of_named(props, "again").expect("a free name");
            let children = ctx.children();
            self.0.line(format!(
                "children={} child={} missing={}",
                children[0].path().name(),
                ctx.child("again") == Some(again),
                ctx.child("missing").is_some()
            ));
        }
        let (log, tasks) = (self.0.clone(), self.1.clone());
        ctx.dispatcher()
            .execute(move || {
                let thread = std::thread::current();
                let on_default = thread
                    .name()
                    .unwrap_or_default()
                    .starts_with("lc-pekko.actor.default-dispatcher-");
                log.line(format!("{name} task on default={on_default}"));
                tasks.send(()).expect("the harness waits");
            })
            .expect("a running system");
        Ok(())
    }
}

pub fn context_accessors(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let (tasks, ran) = channel();
    let kept = log.clone();
    spawn(system, "first", move || {
        Reports(kept.clone(), tasks.clone())
    })?;
    wait(&ran)?;
    wait(&ran)?;
    log.sort();
    Ok(())
}

pub fn context_task_failure(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let events = subscribe(system, log, Channel::Error)?;
    let dispatcher = system.dispatcher();
    let rejected = |e: Throwable| e.to_string();
    dispatcher
        .execute(|| throw(Throwable::illegal_state("boom")))
        .map_err(rejected)?;
    wait(&events)?;
    let (ran, done) = channel();
    dispatcher
        .execute(move || ran.send(()).expect("the harness waits"))
        .map_err(rejected)?;
    wait(&done)?;
    log.line("still running tasks");
    Ok(())
}
