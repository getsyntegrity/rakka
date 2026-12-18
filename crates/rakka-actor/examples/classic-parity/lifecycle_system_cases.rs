// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! The `lifecycle` scenarios of `systemActorOf` and of the released props, as `LifecycleOracle.java` drives them.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use rakka_actor::actor::ActorError;
use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::{ActorSystem, Settings};
use rakka_actor::config::Config;

use crate::lifecycle_cases::{Log, WAIT, await_end};

/// `pekko.actor.deployment."/deployed".mailbox` names a mailbox that does not exist.
pub fn settings() -> Result<Settings, String> {
    let config =
        Config::parse_string(r#"pekko.actor.deployment."/deployed".mailbox = missing-mailbox"#)
            .map_err(|e| e.to_string())?
            .with_fallback(&Config::default_reference())
            .resolve()
            .map_err(|e| e.to_string())?;
    let read = rakka_actor::config::Settings::new("lc", config).map_err(|e| e.to_string())?;
    Settings::from_config(&read).map_err(|e| e.to_string())
}

fn wait<T>(receiver: &Receiver<T>) -> Result<T, String> {
    receiver.recv_timeout(WAIT).map_err(|e| e.to_string())
}

/// Records where it stops.
struct Stops(Log, Sender<()>);

impl Actor for Stops {
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let path = ctx.self_ref().path().to_string_without_address();
        self.0.line(format!("stopped {path}"));
        let _ = self.1.send(());
        Ok(())
    }
}

fn stops(log: &Log) -> (Props, Receiver<()>) {
    let (says, stopped) = channel();
    let log = log.clone();
    let props = Props::new_with_context(move |_| Stops(log.clone(), says.clone()));
    (props, stopped)
}

fn without_uids(message: &str) -> String {
    let mut pieces = message.split('#');
    let mut text = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        text.push_str(piece.trim_start_matches(|c: char| c == '-' || c.is_ascii_digit()));
    }
    text
}

fn make(system: &ActorSystem, log: &Log, name: &str) {
    let (props, _) = stops(log);
    match system.system_actor_of(props, name) {
        Ok(actor) => {
            let under = actor.path().parent() == *system.system_guardian().path();
            let path = actor.path().to_string_without_address();
            log.line(format!("made {path} under system guardian={under}"));
        }
        Err(refused) => {
            let message = match &refused {
                ActorError::InvalidActorName(e) => e.message(),
                ActorError::IllegalState(e) => e.message(),
                ActorError::IllegalArgument(e) => e.message(),
                ActorError::Configuration(e) => e.message(),
            };
            let class = refused.class().java_name();
            log.line(format!("[{name}] {class}: {}", without_uids(message)));
        }
    }
}

pub fn system_actor_of(system: &ActorSystem, log: &Log) -> Result<(), String> {
    for name in ["mine", "mine", "", "a/b", "deployed"] {
        make(system, log, name);
    }
    system.terminate();
    await_end(system, log)?;
    make(system, log, "late");
    Ok(())
}

pub fn system_actor_order(system: &ActorSystem, log: &Log) -> Result<(), String> {
    let (props, stopped) = stops(log);
    let first = system
        .system_actor_of(props, "alone")
        .map_err(|e| e.to_string())?;
    system.stop(&first);
    wait(&stopped)?;
    system
        .system_actor_of(stops(log).0, "last")
        .map_err(|e| e.to_string())?;
    system
        .actor_of_named(stops(log).0, "first")
        .map_err(|e| e.to_string())?;
    system.terminate();
    await_end(system, log)
}

pub fn props_released(system: &ActorSystem, log: &Log) -> Result<(), String> {
    // what the factory captures is retained exactly as long as the props are
    let captured = Arc::new(());
    let (says, stopped) = channel();
    let (in_factory, kept) = (captured.clone(), log.clone());
    let props = Props::new_with_context(move |_| {
        let _ = &in_factory;
        Stops(kept.clone(), says.clone())
    });
    let actor: ActorRef = system
        .actor_of_named(props, "holder")
        .map_err(|e| e.to_string())?;
    let running = Arc::strong_count(&captured) > 1;
    log.line(format!("retained while running={running}"));
    system.stop(&actor);
    wait(&stopped)?;
    let (terminated, watched) = channel();
    let watcher = Props::new(move || Watching(actor.clone(), terminated.clone()));
    system.actor_of(watcher).map_err(|e| e.to_string())?;
    wait(&watched)?;
    log.line("stopped=true");
    let end = Instant::now() + WAIT;
    while Arc::strong_count(&captured) > 1 && Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let released = Arc::strong_count(&captured) == 1;
    log.line(format!("released={released}"));
    Ok(())
}

/// Says when `target` terminated, and holds no longer than that.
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
