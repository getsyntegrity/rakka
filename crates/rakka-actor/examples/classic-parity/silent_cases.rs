// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala (Apache-2.0).
//! The `silent` command: drives Rakka as `SilentOracle.java` drives Pekko; stdin is the name of one scenario.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, DeadLetter};

const WAIT: Duration = Duration::from_secs(10);

/// The lines of one run.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    fn line(&self, line: impl Into<String>) {
        self.0.lock().unwrap().push(line.into());
    }

    fn await_lines(&self, count: usize) -> Result<(), String> {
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

fn terminate(system: &ActorSystem) -> Result<(), String> {
    let ended = system.terminate().wait(WAIT).ok_or("not terminated")?;
    ended.map(drop).map_err(|cause| cause.to_string())
}

fn path(actor: &ActorRef) -> String {
    actor.path().to_string_without_address()
}

/// Watches the recipient of every dead letter, with a custom message when the dead letter is `custom`.
struct DeadRecipientWatcher(Log);

impl Actor for DeadRecipientWatcher {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> bool {
        if let Some(dead) = msg.downcast_ref::<DeadLetter>() {
            match dead.message.downcast_ref::<&str>() {
                Some(&"custom") => ctx.watch_with(&dead.recipient, "gone"),
                _ => ctx.watch(&dead.recipient),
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
            return false;
        }
        true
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

/// The scenarios that change the working directory: only a process of their own may run them.
#[allow(dead_code)] // read by `recorded_pekko.rs`, not by the command line
pub const NEEDS_OWN_PROCESS: &[&str] = &["create-loads-application-config"];

pub fn run(input: &str) -> Result<String, String> {
    let log = Log::default();
    match input.trim() {
        "watch-missed-selection" => watch_missed_selection(&log)?,
        "create-loads-application-config" => create_loads_application_config(&log)?,
        other => return Err(format!("unknown scenario {other}")),
    }
    let lines = log.0.lock().unwrap();
    let quoted: Vec<String> = lines.iter().map(|line| format!("{line:?}")).collect();
    Ok(format!("{{\"lines\":[{}]}}", quoted.join(",")))
}
