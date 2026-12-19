// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/ActorRefSpec.scala (Apache-2.0).
//! `PoisonPill` (AC-CELL-011): the port of "stop when sent a poison pill" (ActorRefSpec.scala:422-440).
//!
//! `ask` is not ported yet, so each of the spec's two asks is a probe actor of its own that is the sender of one request: like
//! the temporary reference of an `ask`, it receives the reply sent to `sender()`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, settle_for_absence, snapshot_of, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, PoisonPill, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::dispatch::Terminated;

type Log = Arc<Mutex<Vec<String>>>;

/// The spec's anonymous actor: it replies "five" to 5 and "null" to 0, and records everything that reaches `receive`.
struct Replier(Log);

impl Actor for Replier {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let reply = match msg.downcast_ref::<i32>() {
            Some(5) => "five",
            Some(0) => "null",
            _ => {
                self.0.lock().unwrap().push("something else".to_owned());
                return Ok(Handled::No);
            }
        };
        self.0.lock().unwrap().push(reply.to_owned());
        ctx.sender().tell(reply, Some(&ctx.self_ref()));
        Ok(Handled::Yes)
    }
}

/// Records the text replies it receives.
struct ReplyProbe(Log);

impl Actor for ReplyProbe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(reply) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No);
        };
        self.0.lock().unwrap().push((*reply).to_owned());
        Ok(Handled::Yes)
    }
}

/// Watches `subject` as soon as it starts and records whom each `Terminated` names.
struct TerminationProbe {
    subject: ActorRef,
    terminated: Log,
}

impl Actor for TerminationProbe {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.subject)?;
        Ok(())
    }

    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(terminated) = msg.downcast_ref::<Terminated>() else {
            return Ok(Handled::No);
        };
        let path = terminated.actor.path().to_string();
        self.terminated.lock().unwrap().push(path);
        Ok(Handled::Yes)
    }
}

fn reply_probe(system: &ActorSystem) -> (ActorRef, Log) {
    let replies = Log::default();
    let recorded = replies.clone();
    let probe = system
        .actor_of(Props::new(move || ReplyProbe(recorded.clone())))
        .unwrap();
    (probe, replies)
}

#[test]
fn stops_when_sent_a_poison_pill_after_answering_the_requests_sent_before_it() {
    let system = RunningSystem::create("t-poison-pill");
    let received = Log::default();
    let recorded = received.clone();
    let subject = system
        .actor_of_named(Props::new(move || Replier(recorded.clone())), "subject")
        .unwrap();
    let (five_asker, five_replies) = reply_probe(&system);
    let (null_asker, null_replies) = reply_probe(&system);

    subject.tell(5_i32, Some(&five_asker));
    subject.tell(0_i32, Some(&null_asker));
    subject.tell(PoisonPill, None);

    wait_until("both replies", || {
        !five_replies.lock().unwrap().is_empty() && !null_replies.lock().unwrap().is_empty()
    });
    assert_eq!(snapshot_of(&five_replies), ["five"]);
    assert_eq!(snapshot_of(&null_replies), ["null"]);

    // `watch(ref); expectTerminated(ref)`: the watch may arrive before or after the actor has stopped
    let terminated = Log::default();
    let (watched, recorded) = (subject.clone(), terminated.clone());
    system
        .actor_of(Props::new(move || TerminationProbe {
            subject: watched.clone(),
            terminated: recorded.clone(),
        }))
        .unwrap();
    wait_until("Terminated", || !terminated.lock().unwrap().is_empty());
    settle_for_absence();
    assert_eq!(
        snapshot_of(&terminated),
        ["pekko://t-poison-pill/user/subject"]
    );
    // `AutoReceivedMessage`: the cell handled the `PoisonPill`, `receive` saw only the two requests
    assert_eq!(snapshot_of(&received), ["five", "null"]);
}
