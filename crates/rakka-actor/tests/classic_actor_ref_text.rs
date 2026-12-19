// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala, actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/LocalActorRefProviderSpec.scala (Apache-2.0).
//! The text of an `ActorRef` and the messages that carry it, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{RunningSystem, wait_until};

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, ErrorEvent, UnhandledMessage};

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

struct Silent;
impl Actor for Silent {}

/// `ActorRef.toString` (`ActorRef.scala:186-188`).
#[test]
fn the_text_of_a_ref_carries_its_uid_only_when_it_has_one() {
    let system = RunningSystem::create("t-ref-text");
    let child = system
        .actor_of_named(Props::new(|| Silent), "child")
        .unwrap();
    let uid = child.path().uid();

    assert_ne!(uid, 0);
    assert_eq!(
        format!("{child:?}"),
        format!("Actor[pekko://t-ref-text/user/child#{uid}]")
    );
    assert_eq!(
        format!("{:?}", system.dead_letters()),
        "Actor[pekko://t-ref-text/deadLetters]"
    );
    assert_eq!(
        format!("{:?}", system.guardian()),
        "Actor[pekko://t-ref-text/user]"
    );
}

/// `ActorSelectionSpec` "take actor incarnation into account when comparing actor references" (`:139-143`, AC-REF-001.3 and
/// AC-REF-001.2): the same name used again gives the same path and another reference, text and place in the order.
#[test]
fn two_incarnations_of_a_name_differ_in_text_and_order_but_not_in_path() {
    let system = RunningSystem::create("t-incarnations");
    let spawn = || system.actor_of_named(Props::new(|| Silent), "abcdefg");
    let first = spawn().unwrap();
    system.stop(&first);
    let reborn = std::cell::RefCell::new(None);
    wait_until("the name to be free", || {
        *reborn.borrow_mut() = spawn().ok();
        reborn.borrow().is_some()
    });
    let second = reborn.take().expect("spawned");

    assert_eq!(second.path(), first.path());
    assert_eq!(second.path().to_string(), first.path().to_string());
    assert_ne!(second, first);
    assert_ne!(second.to_string(), first.to_string());
    let by_uid = first.path().uid().cmp(&second.path().uid());
    assert_eq!(first.cmp(&second), by_uid);
    assert_eq!(second.cmp(&first), by_uid.reverse());
    assert_eq!(first.cmp(&first.clone()), std::cmp::Ordering::Equal);
}

/// Asks the supervisor for a child.
struct Spawn(Props, Sender<ActorRef>);

struct Supervisor;
impl Actor for Supervisor {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(Spawn(props, born)) = msg.downcast_ref::<Spawn>() else {
            return Ok(Handled::No);
        };
        born.send(ctx.actor_of(props.clone()).unwrap()).unwrap();
        Ok(Handled::Yes)
    }
}

/// Watches `subject`. With `report` it is the spec's `testActor`, which records what it receives; without it, the spec's
/// `EmptyWatcher`, which handles nothing.
struct Watcher {
    subject: ActorRef,
    watching: Sender<()>,
    report: Option<Sender<String>>,
}
impl Actor for Watcher {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.subject)?;
        self.watching.send(()).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(report) = &self.report else {
            return Ok(Handled::No);
        };
        let line = if let Some(t) = msg.downcast_ref::<Terminated>() {
            format!("terminated {:?}", t.actor)
        } else if let Some(failure) = msg.downcast_ref::<ErrorEvent>() {
            // the spec's `Failed` and `lastSender`: `logFailure` publishes the cause with the failed child as source
            let message = jvm_view::cause(failure)
                .message()
                .unwrap_or_default()
                .to_owned();
            let (source, class) = (
                &failure.log_source,
                jvm_view::cause(failure).class().to_owned(),
            );
            format!("{source} | {class}: {message}")
        } else {
            return Ok(Handled::No);
        };
        report.send(line).unwrap();
        Ok(Handled::Yes)
    }
}

fn watcher(subject: &ActorRef, watching: &Sender<()>, report: Option<Sender<String>>) -> Props {
    let (subject, watching) = (subject.clone(), watching.clone());
    Props::new(move || Watcher {
        subject: subject.clone(),
        watching: watching.clone(),
        report: report.clone(),
    })
}

/// `DeathWatchSpec` "fail a monitor which does not handle Terminated()" (`:215-245`, AC-DW-007, AC-CELL-004).
#[test]
fn a_monitor_that_does_not_handle_terminated_fails_with_a_death_pact_and_stops() {
    let system = RunningSystem::create("t-death-pact");
    let (seen, order) = channel();
    let supervisor = system.actor_of(Props::new(|| Supervisor)).unwrap();
    let child = |props| {
        let (born, child) = channel();
        supervisor.tell(Spawn(props, born), None);
        next(&child)
    };
    let (watching, ready) = channel();
    let failed = child(Props::new(|| Silent));
    let brother = child(watcher(&failed, &watching, None));
    next(&ready);
    let observer = system
        .actor_of(watcher(&brother, &watching, Some(seen.clone())))
        .unwrap();
    next(&ready);
    system.event_stream().subscribe(&observer, Channel::Error);

    failed.tell(Kill, None);

    assert_eq!(
        next(&order),
        format!(
            "{} | org.apache.pekko.actor.ActorKilledException: Kill",
            failed.path()
        )
    );
    assert_eq!(
        next(&order),
        format!(
            "{} | org.apache.pekko.actor.DeathPactException: Monitored actor [Actor[{}#{}]] terminated",
            brother.path(),
            failed.path(),
            failed.path().uid()
        )
    );
    assert_eq!(next(&order), format!("terminated {brother:?}"));
}

struct Unhandled(Sender<String>);
impl Actor for Unhandled {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(u) = msg.downcast_ref::<UnhandledMessage>() else {
            return Ok(Handled::No);
        };
        let message = u.message.downcast_ref::<&str>().expect("a text");
        // the line `TestEventListener` logs, which the spec filters on
        let line = format!("unhandled message from {:?}: {message}", u.sender);
        self.0
            .send(format!("{} | {line}", u.recipient.path()))
            .unwrap();
        Ok(Handled::Yes)
    }
}

/// `LocalActorRefProviderSpec` the three guardian specs (`:68-106`, AC-CELL-004).
#[test]
fn a_message_no_guardian_acts_upon_is_published_as_unhandled() {
    let system = RunningSystem::create("t-guardians");
    let (published, events) = channel();
    let subscriber = system
        .actor_of(Props::new(move || Unhandled(published.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&subscriber, Channel::UnhandledMessage);

    for (path, recipient, message) in [
        ("/", "pekko://t-guardians/", "Hello, Mr. Root Guardian"),
        (
            "/user",
            "pekko://t-guardians/user",
            "Hello, Mr. User Guardian",
        ),
        (
            "/system",
            "pekko://t-guardians/system",
            "Hello, Mr. System Guardian",
        ),
    ] {
        system.actor_selection(path).unwrap().tell(message, None);

        let line =
            format!("unhandled message from Actor[pekko://t-guardians/deadLetters]: {message}");
        assert_eq!(next(&events), format!("{recipient} | {line}"));
    }
}
