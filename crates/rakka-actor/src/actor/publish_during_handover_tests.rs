// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala:174-187, event/EventStream.scala:51-54 and actor/RepointableActorRef.scala (Apache-2.0).
//! Publishing on the event stream while a subscriber is handing its queues over: the stream of an actor system never asks a
//! subscriber whether it terminated (`sys ne null`), so a publication does not wait for the hand-over to know its subscribers.
//! The real cell is replaced by one that stops at its first message until the test releases it.

use crate::actor::ActorPath;
use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::props::AnyMessage;
use crate::actor::repointable::{PushPolicy, RepointableActorRef};
use crate::actor::system::{ActorSystem, Settings};
use crate::dispatch::sysmsg::SystemMessage;
use crate::event::{Activity, Channel, DeadLetter, ErrorEvent, WarningEvent};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(5);

/// Stops at "m1" until released; `then` runs for every text message, after that stop.
struct GatedCell {
    path: ActorPath,
    entered: Mutex<Sender<()>>,
    release: Mutex<Receiver<()>>,
    then: Box<dyn Fn(&str) + Send + Sync>,
}

impl InternalActorRef for GatedCell {
    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        let Some(text) = msg.downcast_ref::<String>() else {
            return; // an event delivered to this subscriber
        };
        if text == "m1" {
            self.entered.lock().unwrap().send(()).unwrap();
            self.release.lock().unwrap().recv().unwrap();
        }
        (self.then)(text);
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

/// A hand-over running on its own thread and stopped inside the real cell.
struct HandOver {
    reference: Arc<RepointableActorRef>,
    release: Sender<()>,
    done: Receiver<()>,
}

fn system(unstarted_push_timeout: Duration) -> ActorSystem {
    ActorSystem::create_with_settings(
        "kcr",
        Settings {
            unstarted_push_timeout,
            ..Settings::default()
        },
    )
    .unwrap()
}

fn unstarted(system: &ActorSystem, name: &str, timeout: Duration) -> Arc<RepointableActorRef> {
    RepointableActorRef::for_actor(
        ActorPath::from_string(&format!("pekko://kcr/user/{name}")).unwrap(),
        system.guardian(),
        Box::new(|_| unreachable!("the real cell is handed over directly")),
        PushPolicy {
            timeout,
            events: system.0.events.clone(),
            dead_letters: system.0.dead_letters.clone(),
        },
    )
}

/// Queues `messages` and starts the hand-over; returns once it is inside the real cell.
fn hand_over(
    reference: Arc<RepointableActorRef>,
    messages: &[&str],
    then: impl Fn(&str) + Send + Sync + 'static,
) -> HandOver {
    for message in messages {
        reference.tell(Arc::new((*message).to_owned()), None);
    }
    let (entered_tx, entered) = channel();
    let (release, release_rx) = channel();
    let (done_tx, done) = channel();
    let cell = Arc::new(GatedCell {
        path: reference.path().clone(),
        entered: Mutex::new(entered_tx),
        release: Mutex::new(release_rx),
        then: Box::new(then),
    });
    let handing_over = reference.clone();
    std::thread::spawn(move || {
        handing_over.replace_with(cell);
        let _ = done_tx.send(());
    });
    entered
        .recv_timeout(DEADLINE)
        .expect("the hand-over reaches the real cell");
    HandOver {
        reference,
        release,
        done,
    }
}

fn dead_letter(system: &ActorSystem) -> DeadLetter {
    DeadLetter {
        message: Arc::new("lost".to_owned()),
        sender: system.0.dead_letters.clone(),
        recipient: system.0.dead_letters.clone(),
    }
}

fn error_event() -> ErrorEvent {
    ErrorEvent {
        cause: None,
        log_source: "kcr".to_owned(),
        log_class: "kcr".to_owned(),
        message: Some("crossed".to_owned()),
        activity: Activity::Other,
    }
}

#[test]
fn a_publication_from_the_hand_over_ends_while_another_thread_publishes_to_that_subscriber() {
    let timeout = Duration::from_secs(10);
    let system = system(timeout);
    let reference = unstarted(&system, "r", timeout);
    system
        .event_stream()
        .subscribe(&ActorRef(reference.clone()), Channel::DeadLetter);
    let stream_system = system.clone();
    let hand_over = hand_over(reference, &["m1", "m2"], move |text| {
        if text == "m2" {
            let stream = &stream_system.0.events;
            stream.publish_dead_letter(dead_letter(&stream_system));
        }
    });

    let (published_tx, published) = channel();
    let publishing_system = system.clone();
    std::thread::spawn(move || {
        let stream = &publishing_system.0.events;
        stream.publish_dead_letter(dead_letter(&publishing_system));
        let _ = published_tx.send(());
    });
    // until the publisher waits to deliver to the subscriber, or has returned
    let deadline = Instant::now() + DEADLINE;
    let mut returned = false;
    while hand_over.reference.waiting_senders() == 0 && !returned {
        assert!(Instant::now() < deadline, "the publisher did neither");
        returned = published.try_recv().is_ok();
        std::thread::sleep(Duration::from_millis(1));
    }
    hand_over.release.send(()).unwrap();

    hand_over
        .done
        .recv_timeout(DEADLINE)
        .expect("the hand-over ends");
    if !returned {
        published
            .recv_timeout(DEADLINE)
            .expect("the publication ends");
    }
}

fn publish_on(system: &ActorSystem, channel: Channel) {
    let events = &system.0.events;
    match channel {
        Channel::Error => events.publish_error(error_event()),
        Channel::Warning => events.publish_warning(WarningEvent {
            log_source: "kcr".to_owned(),
            log_class: "kcr".to_owned(),
            message: Some("crossed".to_owned()),
            cause: None,
        }),
        _ => events.publish_dead_letter(dead_letter(system)),
    }
}

/// Two subscribers of `channel`, each publishing to it while both are being handed over.
fn assert_crossed_hand_overs_end(channel: Channel, timeout: Duration) {
    let system = system(timeout);
    let both_handing_over = Arc::new(Barrier::new(2));
    let hand_overs: Vec<HandOver> = ["r1", "r2"]
        .into_iter()
        .map(|name| {
            let reference = unstarted(&system, name, timeout);
            system
                .event_stream()
                .subscribe(&ActorRef(reference.clone()), channel);
            let (publishing_system, both) = (system.clone(), both_handing_over.clone());
            hand_over(reference, &["m1"], move |_| {
                both.wait();
                publish_on(&publishing_system, channel);
            })
        })
        .collect();

    for hand_over in &hand_overs {
        hand_over.release.send(()).unwrap();
    }

    for hand_over in &hand_overs {
        hand_over
            .done
            .recv_timeout(DEADLINE)
            .expect("both hand-overs end");
    }
}

// short: delivering to the other subscriber waits for its hand-over at most this long, as in Pekko
const SHORT: Duration = Duration::from_millis(200);

macro_rules! crossed_cases {
    ($($name:ident: $channel:ident, $timeout:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_crossed_hand_overs_end(Channel::$channel, $timeout);
        }
    )*};
}

crossed_cases! {
    two_subscribers_that_publish_while_they_are_handed_over_both_finish: Error, SHORT;
    crossed_error_hand_overs_end_with_a_zero_timeout: Error, Duration::ZERO;
    crossed_dead_letter_hand_overs_end_after_a_positive_timeout: DeadLetter, SHORT;
    crossed_dead_letter_hand_overs_end_with_a_zero_timeout: DeadLetter, Duration::ZERO;
    crossed_all_dead_letters_hand_overs_end_after_a_positive_timeout: AllDeadLetters, SHORT;
    crossed_all_dead_letters_hand_overs_end_with_a_zero_timeout: AllDeadLetters, Duration::ZERO;
    crossed_warning_hand_overs_end_after_a_positive_timeout: Warning, SHORT;
    crossed_warning_hand_overs_end_with_a_zero_timeout: Warning, Duration::ZERO;
}
