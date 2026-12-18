// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala,
// actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala and
// actor-tests/src/test/scala/org/apache/pekko/event/LoggingReceiveSpec.scala (Apache-2.0).
//! Integration: `pekko.actor.debug.lifecycle` read from a `Config` makes a real system publish what happens to its actors
//! (AC-CELL-007.1, 007.3, 008.1, 008.2, 023). The order between the events and the hooks is compared with Pekko by the recorded cases
//! `ld-*`. No component is replaced.

#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;

use jvm_view::Thrown;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::config::Config;
use rakka_actor::event::{Channel, DebugEvent};

const WAIT: Duration = Duration::from_secs(10);

/// A system that is terminated when the test ends, also on failure.
struct Started(ActorSystem);

impl Drop for Started {
    fn drop(&mut self) {
        self.0.terminate().wait(WAIT);
    }
}

fn create(config: &str) -> Started {
    let config = Config::parse_string(config).expect("HOCON");
    Started(ActorSystem::create_from_config("sys", config).expect("created"))
}

/// Fails on "crash"; on any other message it tells the subscriber that it is done, after what it published before.
struct Fragile(ActorRef);

impl Actor for Fragile {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"crash") => return Err(Thrown::illegal_state("crash").raised()),
            _ => self.0.tell("done", None),
        }
        Ok(Handled::Yes)
    }
}

/// What the subscriber passes on to the test.
enum Seen {
    Event(DebugEvent),
    Done,
}

/// Passes on the debug events of `/user/fragile` and the "done" it tells.
struct Subscriber(Sender<Seen>);

impl Actor for Subscriber {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<DebugEvent>() {
            Some(event) if event.log_source.ends_with("/user/fragile") => {
                self.0.send(Seen::Event(event.clone())).unwrap();
            }
            Some(_) => {}
            None => self.0.send(Seen::Done).unwrap(),
        }
        Ok(Handled::Yes)
    }
}

/// Restarts an actor once and gives the class and text of what was reported about it, up to the message it processed
/// afterwards.
fn restart_once(config: &str) -> Vec<(String, String)> {
    let system = create(config);
    let (to_test, received) = channel();
    let subscriber = system
        .0
        .actor_of(Props::new(move || Subscriber(to_test.clone())))
        .unwrap();
    system
        .0
        .event_stream()
        .subscribe(&subscriber, Channel::Debug);
    let fragile = system
        .0
        .actor_of_named(Props::new(move || Fragile(subscriber.clone())), "fragile")
        .unwrap();
    fragile.tell("crash", None);
    fragile.tell("after", None);
    let mut reported = Vec::new();
    loop {
        match received.recv_timeout(WAIT).expect("the restart ended") {
            Seen::Event(event) => reported.push((event.log_class, event.message)),
            Seen::Done => return reported,
        }
    }
}

#[test]
fn debug_lifecycle_on_reports_a_restart_with_the_class_of_the_actor() {
    let class = std::any::type_name::<Fragile>().to_owned();
    assert_eq!(
        restart_once("pekko.actor.debug.lifecycle = on"),
        [
            (class.clone(), "restarting".to_owned()),
            (class, "restarted".to_owned()),
        ]
    );
}

#[test]
fn a_restart_is_not_reported_by_default() {
    assert_eq!(restart_once(""), []);
}

/// An actor with one child, which it has to wait for when it stops.
struct Parent;

impl Actor for Parent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.actor_of(Props::new(|| Child)).unwrap();
        Ok(())
    }

    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

struct Child;

impl Actor for Child {
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

#[test]
fn stopping_an_actor_with_a_child_is_reported_when_it_starts_to_wait_and_when_it_has_stopped() {
    let system = create("pekko.actor.debug.lifecycle = on");
    let (to_test, received) = channel();
    let subscriber = system
        .0
        .actor_of(Props::new(move || Subscriber(to_test.clone())))
        .unwrap();
    system
        .0
        .event_stream()
        .subscribe(&subscriber, Channel::Debug);
    let parent = system
        .0
        .actor_of_named(Props::new(|| Parent), "fragile")
        .unwrap();
    system.0.stop(&parent);

    let class = std::any::type_name::<Parent>().to_owned();
    for expected in ["stopping", "stopped"] {
        match received.recv_timeout(WAIT).expect("reported") {
            Seen::Event(event) => {
                assert_eq!(
                    (event.log_class, event.message),
                    (class.clone(), expected.to_owned())
                );
            }
            Seen::Done => panic!("nothing tells the subscriber that it is done"),
        }
    }
}

/// Watches or unwatches the actor it is given, as `supervisor.watch(actor)` does in the spec.
struct Observer;

impl Actor for Observer {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some((subject, on)) = msg.downcast_ref::<(ActorRef, bool)>() else {
            return Ok(Handled::No);
        };
        if *on {
            ctx.watch(subject)?;
        } else {
            ctx.unwatch(subject);
        }
        Ok(Handled::Yes)
    }
}

/// `LoggingReceiveSpec.scala:231-251`, "log DeathWatch events if requested": the watched actor reports both changes under its
/// own path and class (AC-DW-011).
#[test]
fn death_watch_events_are_logged_by_the_watched_actor() {
    let system = create("pekko.actor.debug.lifecycle = on");
    let (to_test, received) = channel();
    let subscriber = system
        .0
        .actor_of(Props::new(move || Subscriber(to_test.clone())))
        .unwrap();
    system
        .0
        .event_stream()
        .subscribe(&subscriber, Channel::Debug);
    let observer = system.0.actor_of(Props::new(|| Observer)).unwrap();
    let actor = system
        .0
        .actor_of_named(Props::new(move || Fragile(subscriber.clone())), "fragile")
        .unwrap();
    for (on, expected) in [(true, "now watched by "), (false, "no longer watched by ")] {
        observer.tell((actor.clone(), on), None);
        let event = loop {
            match received.recv_timeout(WAIT).expect("a debug event") {
                Seen::Event(event) if event.message.contains("watched") => break event,
                _ => {}
            }
        };
        assert_eq!(event.message, format!("{expected}{observer:?}"));
        assert_eq!(event.log_source, actor.path().to_string());
        assert_eq!(event.log_class, std::any::type_name::<Fragile>());
    }
}
