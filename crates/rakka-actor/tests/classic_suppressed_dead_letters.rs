// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala (Apache-2.0).
//! `SuppressedDeadLetter` for the messages Pekko marks `DeadLetterSuppression`, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, settle_for_absence, snapshot_of, wait_until};

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, PoisonPill, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, DeadLetter, SuppressedDeadLetter};

type Log = Arc<Mutex<Vec<String>>>;

/// One line for every dead-letter event it receives: kind, message, sender and recipient.
struct DeadLetterLog(Log);

fn describe(message: &AnyMessage) -> &'static str {
    if message.is::<PoisonPill>() {
        "PoisonPill"
    } else if message.is::<Terminated>() {
        "Terminated"
    } else if message.is::<&str>() {
        "text"
    } else {
        "other" // a system message: private, as in Pekko
    }
}

impl Actor for DeadLetterLog {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let (kind, message, sender, recipient) = if let Some(d) = msg.downcast_ref::<DeadLetter>() {
            ("dead", &d.message, &d.sender, &d.recipient)
        } else if let Some(d) = msg.downcast_ref::<SuppressedDeadLetter>() {
            ("suppressed", &d.message, &d.sender, &d.recipient)
        } else {
            return Ok(Handled::No);
        };
        self.0.lock().unwrap().push(format!(
            "{kind} {} {} {}",
            describe(message),
            sender.path().name(),
            recipient.path().name()
        ));
        Ok(Handled::Yes)
    }
}

fn subscriber(system: &ActorSystem, channels: &[Channel]) -> Log {
    let log = Log::default();
    let recorded = log.clone();
    let listener = system
        .actor_of(Props::new(move || DeadLetterLog(recorded.clone())))
        .unwrap();
    for channel in channels {
        system.event_stream().subscribe(&listener, *channel);
    }
    log
}

struct Idle;

impl Actor for Idle {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

fn stopped_actor(system: &ActorSystem, name: &str) -> ActorRef {
    let actor = system.actor_of_named(Props::new(|| Idle), name).unwrap();
    system.stop(&actor);
    wait_until("the actor to terminate", || actor.is_terminated());
    actor
}

fn expect_exactly(log: &Log, expected: &[&str]) {
    wait_until("the dead-letter events", || {
        log.lock().unwrap().len() >= expected.len()
    });
    settle_for_absence();
    assert_eq!(snapshot_of(log), expected);
}

#[test]
fn suppressible_messages_to_a_stopped_actor_are_published_only_as_suppressed_dead_letters() {
    let system = RunningSystem::create("suppressed-stopped");
    let sender = system.actor_of_named(Props::new(|| Idle), "from").unwrap();
    let stopped = stopped_actor(&system, "gone");
    let dead = subscriber(&system, &[Channel::DeadLetter]);
    let suppressed = subscriber(&system, &[Channel::SuppressedDeadLetter]);
    let all = subscriber(&system, &[Channel::AllDeadLetters]);

    stopped.tell(PoisonPill, Some(&sender));
    stopped.tell(PoisonPill, None);
    let terminated = Terminated {
        actor: sender.clone(),
        existence_confirmed: true,
        address_terminated: false,
    };
    stopped.tell(terminated, None);
    stopped.tell("after", None);

    // the recipient of a suppressed dead letter is `deadLetters`, not the stopped actor
    let hidden = [
        "suppressed PoisonPill from deadLetters",
        "suppressed PoisonPill deadLetters deadLetters",
        "suppressed Terminated deadLetters deadLetters",
    ];
    let shown = "dead text deadLetters gone";
    expect_exactly(&suppressed, &hidden);
    expect_exactly(&dead, &[shown]);
    expect_exactly(&all, &[hidden[0], hidden[1], hidden[2], shown]);
}

#[test]
fn suppressible_messages_to_dead_letters_are_published_only_as_suppressed_dead_letters() {
    let system = RunningSystem::create("suppressed-direct");
    let dead = subscriber(&system, &[Channel::DeadLetter]);
    let suppressed = subscriber(&system, &[Channel::SuppressedDeadLetter]);

    system.dead_letters().tell(PoisonPill, None);
    system.dead_letters().tell("normal", None);

    expect_exactly(
        &suppressed,
        &["suppressed PoisonPill deadLetters deadLetters"],
    );
    expect_exactly(&dead, &["dead text deadLetters deadLetters"]);
}

#[test]
fn a_subscriber_of_two_dead_letter_channels_receives_each_event_once() {
    let system = RunningSystem::create("suppressed-once");
    let both = subscriber(&system, &[Channel::DeadLetter, Channel::AllDeadLetters]);

    system.dead_letters().tell("normal", None);

    expect_exactly(&both, &["dead text deadLetters deadLetters"]);
}

#[test]
fn dead_letters_subscribed_to_all_dead_letters_does_not_publish_without_end() {
    let system = RunningSystem::create("suppressed-own");
    let all = subscriber(&system, &[Channel::AllDeadLetters]);
    system
        .event_stream()
        .subscribe(&system.dead_letters(), Channel::AllDeadLetters);

    system.dead_letters().tell("normal", None);
    system.dead_letters().tell(PoisonPill, None);

    // `deadLetters` is never handed a `DeadLetter`; the `SuppressedDeadLetter` it is handed is dead-lettered once
    wait_until("three events", || all.lock().unwrap().len() >= 3);
    settle_for_absence();
    let mut events = snapshot_of(&all);
    events.sort();
    assert_eq!(
        events,
        [
            "dead other deadLetters deadLetters",
            "dead text deadLetters deadLetters",
            "suppressed PoisonPill deadLetters deadLetters",
        ]
    );
}

#[test]
fn stopping_a_stopped_actor_publishes_its_terminate_as_a_suppressed_dead_letter() {
    let system = RunningSystem::create("suppressed-terminate");
    let stopped = stopped_actor(&system, "gone");
    let dead = subscriber(&system, &[Channel::DeadLetter]);
    let suppressed = subscriber(&system, &[Channel::SuppressedDeadLetter]);

    system.stop(&stopped);

    expect_exactly(&suppressed, &["suppressed other gone deadLetters"]);
    expect_exactly(&dead, &[]);
}

/// Watches `subject` once started.
struct Watcher(ActorRef);

impl Actor for Watcher {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.0)?;
        Ok(())
    }

    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

/// Stays in `post_stop` until released, so it has not yet notified its watchers.
struct StopsWhenReleased(Arc<Mutex<Receiver<()>>>);

impl Actor for StopsWhenReleased {
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        let released = self.0.lock().unwrap().recv_timeout(Duration::from_secs(10));
        released.expect("released by the test");
        Ok(())
    }

    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

#[test]
fn a_death_notification_for_a_stopped_watcher_is_a_suppressed_dead_letter() {
    let system = RunningSystem::create("suppressed-notification");
    let (release, released) = channel();
    let released = Arc::new(Mutex::new(released));
    let subject = system
        .actor_of_named(
            Props::new(move || StopsWhenReleased(released.clone())),
            "subject",
        )
        .unwrap();
    let watched = subject.clone();
    let watcher = system
        .actor_of_named(Props::new(move || Watcher(watched.clone())), "watcher")
        .unwrap();
    let suppressed = subscriber(&system, &[Channel::SuppressedDeadLetter]);
    // the watch is queued before `subject` learns it has to stop
    settle_for_absence();

    system.stop(&subject);
    system.stop(&watcher);
    wait_until("the watcher to terminate", || watcher.is_terminated());
    release.send(()).unwrap();

    // from and to the watcher whose mailbox is closed; its `Unwatch` pending at `subject` is ignored by `deadLetters`
    expect_exactly(&suppressed, &["suppressed other watcher deadLetters"]);
}
