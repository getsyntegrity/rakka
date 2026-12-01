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

pub fn run(input: &str) -> Result<String, String> {
    let log = Log::default();
    match input.trim() {
        "watch-missed-selection" => watch_missed_selection(&log)?,
        other => return Err(format!("unknown scenario {other}")),
    }
    let lines = log.0.lock().unwrap();
    let quoted: Vec<String> = lines.iter().map(|line| format!("{line:?}")).collect();
    Ok(format!("{{\"lines\":[{}]}}", quoted.join(",")))
}
