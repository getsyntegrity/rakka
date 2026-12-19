// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala (Apache-2.0).
//! The `silent` command: drives Rakka as `SilentOracle.java` drives Pekko; stdin is the name of one scenario.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::config::Config;
use rakka_actor::dispatch::Terminated;
use rakka_actor::dispatch::queue_semantics::MessageQueueSemantics;
use rakka_actor::event::{Channel, DeadLetter};

const WAIT: Duration = Duration::from_secs(10);

/// The lines of one run.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    pub fn len(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    pub fn line(&self, line: impl Into<String>) {
        self.0.lock().unwrap().push(line.into());
    }

    pub fn await_lines(&self, count: usize) -> Result<(), String> {
        let deadline = Instant::now() + WAIT;
        while self.0.lock().unwrap().len() < count {
            if Instant::now() > deadline {
                return Err(format!("timed out after {:?}", self.0.lock().unwrap()));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
}

pub fn terminate(system: &ActorSystem) -> Result<(), String> {
    let ended = system.terminate().wait(WAIT).ok_or("not terminated")?;
    ended.map(drop).map_err(|cause| cause.to_string())
}

pub fn path(actor: &ActorRef) -> String {
    actor.path().to_string_without_address()
}

/// Watches the recipient of every dead letter, with a custom message when the dead letter is `custom`.
struct DeadRecipientWatcher(Log);

impl Actor for DeadRecipientWatcher {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(dead) = msg.downcast_ref::<DeadLetter>() {
            match dead.message.downcast_ref::<&str>() {
                Some(&"custom") => ctx.watch_with(&dead.recipient, "gone")?,
                _ => ctx.watch(&dead.recipient)?,
            }
        } else if let Some(t) = msg.downcast_ref::<Terminated>() {
            self.0.line(format!(
                "terminated {} confirmed={} address={}",
                path(&t.actor),
                t.existence_confirmed,
                t.address_terminated
            ));
        } else if let Some(custom) = msg.downcast_ref::<&str>() {
            self.0
                .line(format!("{custom} from {}", path(&ctx.sender())));
        } else {
            return Ok(Handled::No);
        }
        Ok(Handled::Yes)
    }
}

fn watch_missed_selection(log: &Log) -> Result<(), String> {
    let system = ActorSystem::create("watch").map_err(|e| e.to_string())?;
    let recorded = log.clone();
    let props = Props::new(move || DeadRecipientWatcher(recorded.clone()));
    let watcher = system
        .actor_of_named(props, "w")
        .map_err(|e| e.to_string())?;
    system
        .event_stream()
        .subscribe(&watcher, Channel::DeadLetter);
    let miss = |selected: &str, message: &'static str| {
        let selection = system
            .actor_selection(selected)
            .map_err(|e| e.to_string())?;
        selection.tell(message, Some(&watcher));
        Ok::<(), String>(())
    };
    miss("/user/missing", "plain")?;
    log.await_lines(1)?;
    miss("/user/w/none", "custom")?;
    log.await_lines(2)?;
    terminate(&system)
}

/// `ActorSystem::create(name)` with `application` as the `application.conf` of the working directory, which is changed
/// for the whole process while it runs.
fn create_with(
    log: &Log,
    label: &str,
    name: &str,
    application: Option<&str>,
) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let directory = std::env::temp_dir().join(format!("rakka-silent-{}", std::process::id()));
    std::fs::create_dir_all(&directory).map_err(io)?;
    if let Some(text) = application {
        std::fs::write(directory.join("application.conf"), text).map_err(io)?;
    }
    let before = std::env::current_dir().map_err(io)?;
    std::env::set_current_dir(&directory).map_err(io)?;
    let created = ActorSystem::create(name);
    std::env::set_current_dir(before).map_err(io)?;
    std::fs::remove_dir_all(&directory).map_err(io)?;
    let system = match created {
        Ok(system) => system,
        Err(e) => {
            log.line(format!("{label}: rejected={}", e.simple_class_name()));
            return Ok(());
        }
    };
    let settings = system.config_settings().ok_or("no settings")?;
    let greeting = match settings.config().has_path("app.greeting") {
        Ok(true) => settings.config().get_string("app.greeting"),
        _ => Ok("-".to_owned()),
    };
    log.line(format!(
        "{label}: greeting={} log-dead-letters={} creation-timeout={}ms",
        greeting.map_err(|e| e.to_string())?,
        settings.log_dead_letters,
        settings.creation_timeout.as_nanos() / 1_000_000
    ));
    terminate(&system)
}

fn create_loads_application_config(log: &Log) -> Result<(), String> {
    create_with(log, "no application.conf", "app", None)?;
    let application = "app.base = hel\napp.greeting = ${app.base}lo\npekko.log-dead-letters = off\n\
        pekko.actor.creation-timeout = 7s\n";
    create_with(log, "application.conf", "app", Some(application))?;
    let version = "pekko.version = \"0.0.1\"\n";
    create_with(log, "another version", "app", Some(version))?;
    create_with(log, "a syntax error", "app", Some("app = [\n"))?;
    create_with(
        log,
        "a syntax error and a bad name",
        "a b",
        Some("app = [\n"),
    )?;
    create_with(log, "a bad name", "a b", Some("app.greeting = hi\n"))?;
    let soon = "pekko.actor.creation-timeout = soon\n";
    create_with(log, "a bad value", "app", Some(soon))
}

const DEFAULT_DISPATCHER: &str = "pekko.actor.default-dispatcher.";

/// What the reporters took, and the latch that releases the ones holding their thread.
#[derive(Clone, Default)]
struct Held {
    taken: Log,
    released: Arc<(Mutex<bool>, Condvar)>,
}

impl Held {
    fn release(&self) {
        *self.released.0.lock().unwrap() = true;
        self.released.1.notify_all();
    }

    fn taken(&self) -> Vec<String> {
        self.taken.0.lock().unwrap().clone()
    }
}

/// Reports each message it takes; `hold` keeps its thread until the latch opens.
struct Reporter(Held);

impl Actor for Reporter {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let message = msg.downcast_ref::<String>().cloned().unwrap_or_default();
        let name = ctx.self_ref().path().name().to_owned();
        self.0
            .taken
            .line(format!("{name}{}", message.replace("hold", "")));
        if message == "hold" {
            let (lock, opened) = &*self.0.released;
            let guard = lock.lock().unwrap();
            drop(opened.wait_timeout_while(guard, WAIT, |released| !*released));
        }
        Ok(Handled::Yes)
    }
}

pub fn configured(name: &str, config: &str) -> Result<ActorSystem, String> {
    let config = Config::parse_string(config).map_err(|e| e.to_string())?;
    ActorSystem::create_from_config(name, config).map_err(|e| e.to_string())
}

fn reporter(system: &ActorSystem, held: &Held, name: &str) -> Result<ActorRef, String> {
    let held = held.clone();
    let props = Props::new(move || Reporter(held.clone()));
    system
        .actor_of_named(props, name)
        .map_err(|e| e.to_string())
}

fn send(to: &ActorRef, message: &str) {
    to.tell(message.to_owned(), None);
}

/// How many actors of six that never give their thread back get to run.
fn parallelism(log: &Log, label: &str, config: &str) -> Result<(), String> {
    let system = configured("par", config)?;
    let held = Held::default();
    for i in 0..6 {
        send(&reporter(&system, &held, &format!("a{i}"))?, "hold");
    }
    std::thread::sleep(Duration::from_millis(600));
    log.line(format!("{label}: running={}", held.taken().len()));
    held.release();
    held.taken.await_lines(6)?;
    terminate(&system)
}

/// The order in which one thread takes four messages of each of two actors.
fn throughput(log: &Log, throughput: usize) -> Result<(), String> {
    let config = format!(
        "{DEFAULT_DISPATCHER}executor = thread-pool-executor\n\
         {DEFAULT_DISPATCHER}thread-pool-executor.fixed-pool-size = 1\n\
         {DEFAULT_DISPATCHER}throughput = {throughput}"
    );
    let system = configured("thr", &config)?;
    let held = Held::default();
    let gate = reporter(&system, &held, "g")?;
    let a = reporter(&system, &held, "a")?;
    let b = reporter(&system, &held, "b")?;
    send(&a, "0");
    send(&b, "0");
    held.taken.await_lines(2)?;
    std::thread::sleep(Duration::from_millis(100));
    held.taken.0.lock().unwrap().clear();
    send(&gate, "hold");
    held.taken.await_lines(1)?;
    for to in [&a, &b] {
        for i in 1..=4 {
            send(to, &i.to_string());
        }
    }
    held.release();
    held.taken.await_lines(9)?;
    let order = held.taken()[1..9].join(" ");
    log.line(format!("throughput {throughput}: {order}"));
    terminate(&system)
}

fn default_dispatcher_config(log: &Log) -> Result<(), String> {
    let fork_join = format!("{DEFAULT_DISPATCHER}fork-join-executor.");
    parallelism(
        log,
        "fork-join 2",
        &format!("{fork_join}parallelism-min = 2\n{fork_join}parallelism-max = 2"),
    )?;
    let factor = format!(
        "{fork_join}parallelism-min = 1\n{fork_join}parallelism-factor = 100.0\n\
         {fork_join}parallelism-max = 3"
    );
    parallelism(log, "fork-join factor", &factor)?;
    let pool = format!(
        "{DEFAULT_DISPATCHER}executor = thread-pool-executor\n\
         {DEFAULT_DISPATCHER}thread-pool-executor.fixed-pool-size = 4"
    );
    parallelism(log, "thread pool 4", &pool)?;
    throughput(log, 1)?;
    throughput(log, 3)
}

pub const BOUNDED_ONE: &str =
    "mailbox-type = \"org.apache.pekko.dispatch.NonBlockingBoundedMailbox\", mailbox-capacity = 1";

/// Records the text of every dead letter.
struct DeadTexts(Log);

impl Actor for DeadTexts {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(dead) = msg.downcast_ref::<DeadLetter>() else {
            return Ok(Handled::No);
        };
        let text = dead.message.downcast_ref::<String>().cloned();
        self.0.line(text.unwrap_or_default());
        Ok(Handled::Yes)
    }
}

pub fn dead_texts(system: &ActorSystem) -> Result<Log, String> {
    let dead = Log::default();
    let recorded = dead.clone();
    let props = Props::new(move || DeadTexts(recorded.clone()));
    let listener = system
        .actor_of_named(props, "dead")
        .map_err(|e| e.to_string())?;
    system
        .event_stream()
        .subscribe(&listener, Channel::DeadLetter);
    Ok(dead)
}

/// Waits until the dead letters published so far reached the listener that records in `dead`: it hears a barrier sent
/// to `deadLetters` after them.
fn await_dead_letters(system: &ActorSystem, dead: &Log) -> Result<(), String> {
    const BARRIER: &str = "barrier";
    send(&system.dead_letters(), BARRIER);
    let deadline = Instant::now() + WAIT;
    loop {
        let mut lines = dead.0.lock().unwrap();
        if let Some(at) = lines.iter().position(|line| line == BARRIER) {
            lines.remove(at);
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err(format!("no barrier in {lines:?}"));
        }
        drop(lines);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Holds the new actor on its first message, sends it `more` and returns what its mailbox did not take.
pub fn overflow(
    system: &ActorSystem,
    dead: &Log,
    name: &str,
    props: impl Fn(Props) -> Props,
    more: usize,
) -> Result<String, String> {
    dead.0.lock().unwrap().clear();
    let held = Held::default();
    let recorded = held.clone();
    let plain = Props::new(move || Reporter(recorded.clone()));
    let actor = system
        .actor_of_named(props(plain), name)
        .map_err(|e| e.to_string())?;
    send(&actor, "hold");
    held.taken.await_lines(1)?;
    for i in 1..=more {
        send(&actor, &i.to_string());
    }
    await_dead_letters(system, dead)?;
    held.release();
    let dead = dead.0.lock().unwrap().join(" ");
    Ok(dead)
}

fn refused(log: &Log, system: &ActorSystem, name: &str, mailbox: &str) {
    let held = Held::default();
    let props = Props::new(move || Reporter(held.clone())).with_mailbox_id(mailbox);
    match system.actor_of_named(props, name) {
        Ok(_) => log.line(format!("{name}: created")),
        Err(e) => log.line(format!(
            "{name}: ConfigurationException: {} cause={}",
            e.message(),
            e.cause().unwrap_or("null")
        )),
    }
}

fn configured_mailboxes(log: &Log) -> Result<(), String> {
    let config = format!(
        "small {{ {BOUNDED_ONE} }}\n\
         unknown {{ mailbox-type = \"app.NoSuchMailbox\" }}\n\
         empty {{ mailbox-type = \"\" }}\n\
         pekko.actor.deployment.\"/deployed\".mailbox = small"
    );
    let system = configured("mbx", &config)?;
    let dead = dead_texts(&system)?;
    let taken = overflow(&system, &dead, "deployed", |props| props, 2)?;
    log.line(format!("deployment mailbox: dead={taken}"));
    let selected = |props: Props| props.with_mailbox_id("small");
    let taken = overflow(&system, &dead, "selected", selected, 2)?;
    log.line(format!("props mailbox: dead={taken}"));
    refused(log, &system, "u", "unknown");
    refused(log, &system, "e", "empty");
    refused(log, &system, "m", "missing");
    terminate(&system)?;

    let unknown = "pekko.actor.default-mailbox.mailbox-type = \"app.NoSuchMailbox\"";
    let config = Config::parse_string(unknown).map_err(|e| e.to_string())?;
    match ActorSystem::create_from_config("mbx", config) {
        Ok(created) => {
            log.line("default mailbox: created");
            terminate(&created)
        }
        Err(e) => {
            let class = e.simple_class_name();
            log.line(format!("default mailbox: {class}: {}", e.message()));
            Ok(())
        }
    }
}

fn provider(log: &Log, label: &str, name: &str, config: &str) -> Result<(), String> {
    let config = Config::parse_string(config).map_err(|e| e.to_string())?;
    match ActorSystem::create_from_config(name, config) {
        // the only provider a rakka system has
        Ok(system) => {
            log.line(format!("{label}: created LocalActorRefProvider"));
            terminate(&system)
        }
        Err(e) => {
            let class = e.simple_class_name();
            log.line(format!("{label}: {class}: {}", e.message()));
            Ok(())
        }
    }
}

/// A reporter that requires a bounded queue.
struct BoundedReporter(Reporter);

impl Actor for BoundedReporter {
    fn required_message_queue() -> Option<MessageQueueSemantics> {
        Some(MessageQueueSemantics::BOUNDED)
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        self.0.receive(ctx, msg)
    }
}

/// Holds the actor `props` makes on its first message, sends it two more and returns what its mailbox did not take.
fn two_over(
    system: &ActorSystem,
    dead: &Log,
    held: &Held,
    name: &str,
    props: Props,
) -> Result<String, String> {
    dead.0.lock().unwrap().clear();
    held.taken.0.lock().unwrap().clear();
    let actor = system
        .actor_of_named(props, name)
        .map_err(|e| e.to_string())?;
    send(&actor, "hold");
    held.taken.await_lines(1)?;
    send(&actor, "1");
    send(&actor, "2");
    await_dead_letters(system, dead)?;
    held.release();
    let dead = dead.0.lock().unwrap().join(" ");
    Ok(dead)
}

fn required_queue(log: &Log) -> Result<(), String> {
    let requirements = "pekko.actor.mailbox.requirements.\"org.apache.pekko.dispatch.";
    let config =
        format!("small {{ {BOUNDED_ONE} }}\n{requirements}BoundedMessageQueueSemantics\" = small");
    let system = configured("req", &config)?;
    let dead = dead_texts(&system)?;
    let held = Held::default();
    let kept = held.clone();
    let bounded = Props::new(move || BoundedReporter(Reporter(kept.clone())));
    let taken = two_over(&system, &dead, &held, "bounded", bounded)?;
    log.line(format!("requires a bounded queue: dead={taken}"));
    let held = Held::default();
    let kept = held.clone();
    let plain = Props::new(move || Reporter(kept.clone()));
    let taken = two_over(&system, &dead, &held, "plain", plain)?;
    log.line(format!("requires nothing: dead={taken}"));
    terminate(&system)?;
    let missing = format!("{requirements}NoSuchSemantics\" = some-mailbox");
    let config = Config::parse_string(&missing).map_err(|e| e.to_string())?;
    match ActorSystem::create_from_config("req", config) {
        Ok(created) => {
            log.line("a missing class: created");
            terminate(&created)
        }
        Err(e) => {
            let class = e.simple_class_name();
            log.line(format!("a missing class: {class}: {}", e.message()));
            Ok(())
        }
    }
}

fn provider_selection(log: &Log) -> Result<(), String> {
    let key = "pekko.actor.provider = ";
    let bad_path = "\npekko.actor.deployment.\"/a b\".dispatcher = x";
    for value in [
        "local",
        "\"org.apache.pekko.actor.LocalActorRefProvider\"",
        "remote",
        "cluster",
        "\"org.apache.pekko.remote.RemoteActorRefProvider\"",
        "\"app.NoSuchProvider\"",
    ] {
        let label = value.replace('"', "");
        provider(log, &label, "prov", &format!("{key}{value}"))?;
    }
    provider(log, "remote and a bad name", "a b", &format!("{key}remote"))?;
    let config = format!("{key}remote{bad_path}");
    provider(log, "remote and a bad deployment path", "prov", &config)
}

/// The scenarios that change the working directory: only a process of their own may run them.
#[allow(dead_code)] // read by `recorded_pekko.rs`, not by the command line
pub const NEEDS_OWN_PROCESS: &[&str] = &["create-loads-application-config"];

pub fn run(input: &str) -> Result<String, String> {
    let log = Log::default();
    match input.trim() {
        "watch-missed-selection" => watch_missed_selection(&log)?,
        "default-dispatcher-config" => default_dispatcher_config(&log)?,
        "configured-mailboxes" => configured_mailboxes(&log)?,
        "required-queue" => required_queue(&log)?,
        "provider-selection" => provider_selection(&log)?,
        "deployment-dispatcher" => crate::silent_deployment_cases::run(&log)?,
        "create-loads-application-config" => create_loads_application_config(&log)?,
        other => return Err(format!("unknown scenario {other}")),
    }
    let lines = log.0.lock().unwrap();
    let quoted: Vec<String> = lines.iter().map(|line| format!("{line:?}")).collect();
    Ok(format!("{{\"lines\":[{}]}}", quoted.join(",")))
}
