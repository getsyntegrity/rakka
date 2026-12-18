// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala (`EmptyLocalActorRef`) (Apache-2.0).
//! Integration: watching the recipient of a missed actor selection. A real system, no component replaced.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, path_of, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, DeadLetter};

type Log = Arc<Mutex<Vec<String>>>;

fn short(path: String) -> String {
    path.replace("pekko://watch", "")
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
            return Ok(Handled::Yes);
        }
        let line = if let Some(t) = msg.downcast_ref::<Terminated>() {
            format!(
                "terminated {} confirmed={} address={}",
                short(path_of(&t.actor)),
                t.existence_confirmed,
                t.address_terminated
            )
        } else if let Some(custom) = msg.downcast_ref::<&str>() {
            format!("{custom} from {}", short(path_of(&ctx.sender())))
        } else {
            return Ok(Handled::No);
        };
        self.0.lock().unwrap().push(line);
        Ok(Handled::Yes)
    }
}

#[test]
fn watching_the_recipient_of_a_missed_selection_is_answered_with_its_termination() {
    let system = RunningSystem::create("watch");
    let log = Log::default();
    let recorded = log.clone();
    let props = Props::new(move || DeadRecipientWatcher(recorded.clone()));
    let watcher = system.actor_of_named(props, "w").unwrap();
    system
        .event_stream()
        .subscribe(&watcher, Channel::DeadLetter);
    let miss = |path: &str, message: &'static str| {
        let selection = system.actor_selection(path).unwrap();
        selection.tell(message, Some(&watcher));
    };

    miss("/user/missing", "plain");
    wait_until("the first Terminated", || !log.lock().unwrap().is_empty());
    miss("/user/w/none", "custom");
    wait_until("the custom message", || log.lock().unwrap().len() >= 2);

    assert_eq!(
        *log.lock().unwrap(),
        [
            "terminated /user/missing confirmed=false address=false",
            "gone from /user/w/none",
        ]
    );
}
