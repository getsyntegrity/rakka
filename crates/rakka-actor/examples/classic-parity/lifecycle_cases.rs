// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
//! The `lifecycle` command: drives Rakka as `LifecycleOracle.java` drives Pekko; stdin is the name of one scenario.

use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use rakka_actor::actor::system::ActorSystem;

use crate::lifecycle_context_cases as context;

pub const WAIT: Duration = Duration::from_secs(10);

/// The lines of one run.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    pub fn line(&self, line: impl Into<String>) {
        self.0.lock().unwrap().push(line.into());
    }
    pub fn sort(&self) {
        self.0.lock().unwrap().sort();
    }
}

fn await_end(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let end = system
        .when_terminated()
        .wait(WAIT)
        .ok_or("not terminated")?
        .map_err(|cause| cause.to_string())?;
    log.line(format!(
        "terminated {} confirmed={} address={}",
        end.actor.path().to_string_without_address(),
        end.existence_confirmed,
        end.address_terminated
    ));
    Ok(())
}

fn callbacks_order(system: &ActorSystem, log: &Log) -> Result<(), String> {
    for number in 1..=5 {
        let log = log.clone();
        system
            .register_on_termination(move || {
                std::thread::sleep(Duration::from_millis(5));
                let thread = std::thread::current();
                let name = thread.name().unwrap_or_default();
                let on_default = name.starts_with("lc-pekko.actor.default-dispatcher-");
                log.line(format!(
                    "callback {number} on default dispatcher={on_default}"
                ));
            })
            .map_err(|rejected| rejected.to_string())?;
    }
    let completed = system.when_terminated().is_completed();
    log.line(format!("completed before terminate={completed}"));
    let first = system.terminate();
    await_end(system, log)?;
    let same = Arc::ptr_eq(&first, &system.when_terminated());
    log.line(format!("terminate returns whenTerminated={same}"));
    let completed = system.when_terminated().is_completed();
    log.line(format!("completed after={completed}"));
    Ok(())
}

fn register(
    system: &ActorSystem,
    log: &Log,
    label: &str,
    callback: impl FnOnce() + Send + 'static,
) {
    match system.register_on_termination(callback) {
        Ok(()) => log.line(format!("{label} accepted")),
        Err(rejected) => log.line(format!("{label} {rejected}")),
    }
}

fn never(log: &Log) -> impl FnOnce() + Send + 'static {
    let log = log.clone();
    move || log.line("never")
}

fn callbacks_rejected(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let (inner, inner_log) = (system.clone(), log.clone());
    register(system, log, "first", move || {
        register(&inner, &inner_log, "from a callback", never(&inner_log));
    });
    system.terminate();
    await_end(system, log)?;
    register(system, log, "after termination", never(log));
    Ok(())
}

const FAILING_CALLBACK: &str = "callback failed";

/// The failing callback is part of the case: the report the Rust runtime writes for its panic is not output of Pekko and
/// stays off the standard error. Any other panic is still reported.
fn keep_the_expected_panic_off_standard_error() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let previous_hook = panic::take_hook();
        panic::set_hook(Box::new(move |report| {
            if report.payload().downcast_ref::<&str>() != Some(&FAILING_CALLBACK) {
                previous_hook(report);
            }
        }));
    });
}

fn callbacks_failing(system: &ActorSystem, log: &Log) -> Result<(), String> {
    keep_the_expected_panic_off_standard_error();
    let say = |line: &'static str| {
        let log = log.clone();
        move || log.line(line)
    };
    system
        .register_on_termination(say("callback 1"))
        .and_then(|()| system.register_on_termination(|| panic::panic_any(FAILING_CALLBACK)))
        .and_then(|()| system.register_on_termination(say("callback 3")))
        .map_err(|rejected| rejected.to_string())?;
    system.terminate();
    await_end(system, log)
}

fn callbacks_during_terminate(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let seen = Arc::new(AtomicUsize::new(0));
    system.terminate();
    let counted = seen.clone();
    let accepted = system.register_on_termination(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    if accepted.is_err() {
        seen.fetch_add(1, Ordering::SeqCst);
    }
    await_end(system, log)?;
    log.line(format!(
        "callback or rejection {}",
        seen.load(Ordering::SeqCst)
    ));
    Ok(())
}

/// Runs one scenario and prints what it observed, as the oracle does.
pub fn run(input: &str) -> Result<String, String> {
    let system = ActorSystem::create("lc").map_err(|e| e.to_string())?;
    let log = Log::default();
    match input.trim() {
        "callbacks-order" => callbacks_order(&system, &log)?,
        "callbacks-rejected" => callbacks_rejected(&system, &log)?,
        "callbacks-failing" => callbacks_failing(&system, &log)?,
        "callbacks-during-terminate" => callbacks_during_terminate(&system, &log)?,
        "behaviors-handled" => context::behaviors_handled(&system, &log)?,
        "behaviors-death-pact" => context::behaviors_death_pact(&system, &log)?,
        "behaviors-post-stop" => context::behaviors_post_stop(&system, &log)?,
        "context-accessors" => context::context_accessors(&system, &log)?,
        "context-task-failure" => context::context_task_failure(&system, &log)?,
        other => return Err(format!("unknown scenario {other}")),
    }
    let lines: Vec<String> = log
        .0
        .lock()
        .unwrap()
        .iter()
        .map(|l| format!("{l:?}"))
        .collect();
    Ok(format!("{{\"lines\":[{}]}}", lines.join(",")))
}
