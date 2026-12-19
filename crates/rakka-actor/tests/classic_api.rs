//! Public-API contracts of the Classic runtime that the recorded scenarios do not reach directly.
//! Expected values follow Pekko 2.0.0 sources (`DeadLetterActorRef`, `EventStream`, exception formats).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, path_of, settle_for_absence, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, PoisonPill, Props};
use rakka_actor::actor::system::{ActorSystem, Settings};
use rakka_actor::actor::{ActorError, ErrorClass};
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, DeadLetter, UnhandledMessage};

/// Stores every message of type `T` it receives.
struct Collect<T>(Arc<Mutex<Vec<T>>>);
impl<T: Clone + Send + Sync + 'static> Actor for Collect<T> {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<T>() {
            Some(m) => {
                self.0.lock().unwrap().push(m.clone());
                Ok(Handled::Yes)
            }
            None => Ok(Handled::No),
        }
    }
}

fn collector<T: Clone + Send + Sync + 'static>(
    sys: &ActorSystem,
    name: &str,
) -> (ActorRef, Arc<Mutex<Vec<T>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let l = log.clone();
    (
        sys.actor_of_named(Props::new(move || Collect(l.clone())), name)
            .unwrap(),
        log,
    )
}

#[test]
fn exceptions_render_like_java_with_their_jvm_class_names() {
    let cases = [
        (
            ErrorClass::InvalidActorName,
            "org.apache.pekko.actor.InvalidActorNameException",
        ),
        (ErrorClass::IllegalState, "java.lang.IllegalStateException"),
        (
            ErrorClass::IllegalArgument,
            "java.lang.IllegalArgumentException",
        ),
    ];
    for (class, name) in cases {
        assert_eq!(class.java_name(), name);
        assert_eq!(
            ActorError::new(class, "boom").to_string(),
            format!("{name}: boom")
        );
    }
}

#[test]
fn actor_ref_debug_shows_the_full_path() {
    let sys = RunningSystem::create("t-debug");
    let (a, _) = collector::<String>(&sys, "a");
    let shown = format!("{a:?}");
    assert!(
        shown.starts_with("Actor[pekko://t-debug/user/a") && shown.ends_with(']'),
        "{shown}"
    );
    assert_eq!(sys.to_string(), "pekko://t-debug");
}

#[test]
fn system_exposes_its_name_root_path_settings_and_dead_letters() {
    let settings = Settings {
        parallelism: 3,
        throughput: 7,
        ..Settings::default()
    };
    let sys = RunningSystem::create_with_settings("t-meta", settings);
    assert_eq!(sys.name(), "t-meta");
    assert_eq!(sys.root_path().to_string(), "pekko://t-meta/");
    assert_eq!(
        (sys.settings().parallelism, sys.settings().throughput),
        (3, 7)
    );
    assert_eq!(
        sys.dead_letters().path().to_string(),
        "pekko://t-meta/deadLetters"
    );
    assert!(
        sys.dead_letters().is_terminated(),
        "EmptyLocalActorRef.isTerminated, which DeadLetterActorRef inherits"
    );
}

#[test]
fn unsubscribed_actors_stop_receiving_events() {
    let sys = RunningSystem::create("t-unsub");
    let (sub, got) = collector::<DeadLetter>(&sys, "sub");
    sys.event_stream().subscribe(&sub, Channel::DeadLetter);
    let ghost = sys
        .actor_of_named(
            Props::new(|| Collect::<String>(Default::default())),
            "ghost",
        )
        .unwrap();
    ghost.tell(PoisonPill, None);
    wait_until("ghost to stop", || ghost.is_terminated());
    ghost.tell("one".to_string(), None);
    wait_until("first dead letter", || got.lock().unwrap().len() == 1);
    sys.event_stream().unsubscribe(&sub);
    ghost.tell("two".to_string(), None);
    settle_for_absence();
    assert_eq!(got.lock().unwrap().len(), 1, "no event after unsubscribe");
}

#[test]
fn dead_letters_stays_subscribed_to_the_event_stream_and_forwards_what_it_gets() {
    let sys = RunningSystem::create("t-dl-sub");
    let (listener, got) = collector::<DeadLetter>(&sys, "listener");
    sys.event_stream().subscribe(&listener, Channel::DeadLetter);
    sys.event_stream()
        .subscribe(&sys.dead_letters(), Channel::UnhandledMessage);
    let (deaf, _) = collector::<String>(&sys, "deaf");
    for i in 0..3u32 {
        deaf.tell(i, None);
    }
    wait_until("3 dead letters", || got.lock().unwrap().len() == 3);
    for dead in got.lock().unwrap().iter() {
        assert!(dead.message.is::<UnhandledMessage>());
        assert_eq!(
            (path_of(&dead.sender), path_of(&dead.recipient)),
            (
                "pekko://t-dl-sub/deadLetters".into(),
                "pekko://t-dl-sub/deadLetters".into()
            )
        );
    }
}

/// Pekko publishes the dead letter to `deadLetters` again and again, until `StackOverflowError` (Q-REF-12, proposed).
#[test]
fn dead_letters_subscribed_to_dead_letters_does_not_publish_them_again() {
    let sys = RunningSystem::create("t-dl-loop");
    let (listener, got) = collector::<DeadLetter>(&sys, "listener");
    sys.event_stream()
        .subscribe(&sys.dead_letters(), Channel::DeadLetter);
    sys.event_stream().subscribe(&listener, Channel::DeadLetter);
    sys.dead_letters().tell("first".to_string(), None);
    sys.dead_letters().tell("second".to_string(), None);
    wait_until("2 dead letters", || got.lock().unwrap().len() >= 2);
    settle_for_absence();
    let texts: Vec<String> = got
        .lock()
        .unwrap()
        .iter()
        .map(|dead| dead.message.downcast_ref::<String>().unwrap().clone())
        .collect();
    assert_eq!(texts, ["first", "second"]);
}

/// Q-REF-12 (authorized adaptation): the filter is by event type for the own `deadLetters` only. Characterization: it passes
/// on first run, as the filter already exists; it pins that the other subscriptions are untouched, whatever the order.
#[test]
fn the_dead_letters_filter_leaves_other_subscribers_and_other_events_alone() {
    let sys = RunningSystem::create("t-dl-filter");
    let (first, first_got) = collector::<DeadLetter>(&sys, "first");
    let (second, second_got) = collector::<DeadLetter>(&sys, "second");
    let (unhandled, unhandled_got) = collector::<UnhandledMessage>(&sys, "unhandled");
    // subscribers before and after `deadLetters`, which is subscribed through the `AllDeadLetters` channel (a collector of only
    // `DeadLetter` leaves the other `AllDeadLetters` events unhandled, which would publish them again)
    sys.event_stream().subscribe(&first, Channel::DeadLetter);
    sys.event_stream()
        .subscribe(&sys.dead_letters(), Channel::AllDeadLetters);
    sys.event_stream().subscribe(&second, Channel::DeadLetter);
    sys.event_stream()
        .subscribe(&unhandled, Channel::UnhandledMessage);
    sys.dead_letters().tell("one".to_string(), None);
    sys.dead_letters().tell("two".to_string(), None);
    wait_until("both dead letters at both", || {
        first_got.lock().unwrap().len() >= 2 && second_got.lock().unwrap().len() >= 2
    });
    // an event that is no `DeadLetter` still reaches the other subscribers and `deadLetters`, which wraps it once
    let event = UnhandledMessage {
        message: Arc::new("lost".to_string()),
        sender: sys.dead_letters(),
        recipient: sys.dead_letters(),
    };
    sys.event_stream().publish_unhandled(event);
    wait_until("unhandled event at its subscriber", || {
        unhandled_got.lock().unwrap().len() == 1
    });
    wait_until("unhandled event wrapped by deadLetters", || {
        first_got.lock().unwrap().len() >= 3 && second_got.lock().unwrap().len() >= 3
    });
    settle_for_absence();
    let texts = |got: &Arc<Mutex<Vec<DeadLetter>>>| -> Vec<String> {
        let got = got.lock().unwrap();
        let text = |d: &DeadLetter| d.message.downcast_ref::<String>().cloned();
        got.iter().filter_map(text).collect()
    };
    assert_eq!(texts(&first_got), ["one", "two"]);
    assert_eq!(texts(&second_got), ["one", "two"]);
    assert_eq!(first_got.lock().unwrap().len(), 3, "the wrapped event once");
    assert_eq!(unhandled_got.lock().unwrap().len(), 1);
}

#[test]
fn dead_letters_republishes_a_dead_letter_as_is_and_ignores_suppressed_messages() {
    let sys = RunningSystem::create("t-dl");
    let (sub, got) = collector::<DeadLetter>(&sys, "sub");
    sys.event_stream().subscribe(&sub, Channel::DeadLetter);
    // suppressed (DeadLetterSuppression): PoisonPill is not published
    sys.dead_letters().tell(PoisonPill, None);
    // a DeadLetter sent to deadLetters is published unwrapped
    let inner = DeadLetter {
        message: Arc::new("payload".to_string()),
        sender: sub.clone(),
        recipient: sub.clone(),
    };
    sys.dead_letters().tell(inner, None);
    // anything else is wrapped, with the sender (or deadLetters itself) and deadLetters as recipient
    sys.dead_letters().tell("plain".to_string(), Some(&sub));
    sys.dead_letters().tell("anon".to_string(), None);
    wait_until("3 dead letters", || got.lock().unwrap().len() == 3);
    settle_for_absence();
    let got = got.lock().unwrap();
    assert_eq!(got.len(), 3, "PoisonPill must not be published");
    let text = |d: &DeadLetter| d.message.downcast_ref::<String>().cloned().unwrap();
    assert_eq!(text(&got[0]), "payload");
    assert_eq!(
        (path_of(&got[0].sender), path_of(&got[0].recipient)),
        (
            "pekko://t-dl/user/sub".into(),
            "pekko://t-dl/user/sub".into()
        )
    );
    assert_eq!(
        (
            text(&got[1]),
            path_of(&got[1].sender),
            path_of(&got[1].recipient)
        ),
        (
            "plain".into(),
            "pekko://t-dl/user/sub".into(),
            "pekko://t-dl/deadLetters".into()
        )
    );
    assert_eq!(
        (
            text(&got[2]),
            path_of(&got[2].sender),
            path_of(&got[2].recipient)
        ),
        (
            "anon".into(),
            "pekko://t-dl/deadLetters".into(),
            "pekko://t-dl/deadLetters".into()
        )
    );
    drop(got);
}

/// Watches the target it is told about (`Watch(ref)` as a `ActorRef` message).
struct Watcher(Arc<Mutex<Vec<Terminated>>>);
impl Actor for Watcher {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(target) = msg.downcast_ref::<ActorRef>() {
            ctx.watch(target)?;
            Ok(Handled::Yes)
        } else if let Some(t) = msg.downcast_ref::<Terminated>() {
            self.0.lock().unwrap().push(t.clone());
            Ok(Handled::Yes)
        } else {
            Ok(Handled::No)
        }
    }
}

/// `DeadLetterActorRef.specialHandle` answers a `Watch` only when neither the watchee nor the watcher is `deadLetters`
/// (ActorRef.scala:717-724): watching `deadLetters` itself is never answered (oracle case MBX-DL-01, Pekko 2.0.0), while a
/// stopped actor's closed mailbox answers with an unconfirmed `Terminated`.
#[test]
fn watching_dead_letters_is_not_answered_but_watching_a_stopped_actor_is() {
    let sys = RunningSystem::create("t-watch-dl");
    let stopped = sys
        .actor_of_named(
            Props::new(|| Collect::<String>(Default::default())),
            "stopped",
        )
        .unwrap();
    sys.stop(&stopped);
    wait_until("the actor to stop", || stopped.is_terminated());
    let log = Arc::new(Mutex::new(Vec::new()));
    let l = log.clone();
    let w = sys
        .actor_of_named(Props::new(move || Watcher(l.clone())), "w")
        .unwrap();
    w.tell(sys.dead_letters(), None); // watched first: nothing may come of it
    w.tell(stopped.clone(), None);
    wait_until("Terminated for the stopped actor", || {
        !log.lock().unwrap().is_empty()
    });
    settle_for_absence();
    let received = log.lock().unwrap().clone();
    assert_eq!(
        received.len(),
        1,
        "deadLetters must not answer a Watch of itself"
    );
    assert_eq!(received[0].actor, stopped);
    assert!(!received[0].existence_confirmed && !received[0].address_terminated);
}

#[test]
fn stopping_an_actor_that_is_not_top_level_stops_it_directly() {
    struct Parent(Arc<Mutex<Option<ActorRef>>>);
    impl Actor for Parent {
        fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
            *self.0.lock().unwrap() = Some(
                ctx.actor_of_named(Props::new(|| Collect::<String>(Default::default())), "kid")
                    .unwrap(),
            );
            Ok(())
        }
    }
    let sys = RunningSystem::create("t-stop-nested");
    let slot = Arc::new(Mutex::new(None));
    let s = slot.clone();
    let _p = sys
        .actor_of_named(Props::new(move || Parent(s.clone())), "p")
        .unwrap();
    wait_until("child", || slot.lock().unwrap().is_some());
    let kid = slot.lock().unwrap().clone().unwrap();
    sys.stop(&kid);
    wait_until("child stopped", || kid.is_terminated());
}
