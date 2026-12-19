// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala (Apache-2.0).
//! Integration tests (they create a real `ActorSystem` and a real cell in it; docs/testing-policy.md section 1) that live under `src/` because they need
//! `pub(crate)` and private internals (`ActorCell::new_local`, `tell_watchers_we_died`, `watched_by`, `InternalActorRef`): they cannot sit in `tests/`.
//! Not unit tests.
//!
//! `tellWatchersWeDied` (AC-DW-010, DeathWatch.scala:134-164): the parent is skipped and `watchedBy` is emptied in a `finally`. Neither is observable
//! between actors, so the cell is never started and its parent and watchers are references that record the notifications sent to them (substituted
//! boundary). The same notification between running actors: recorded cases w11 and w20.

use super::*;
use crate::actor::Address;
use crate::actor::failure::Failure;
use crate::actor::props::Handled;
use crate::actor::system::ActorSystem;
use crate::event::{Activity, Channel, ErrorEvent, report_dispatch_failure};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// A system that is terminated when the test ends, also by a failure.
struct TerminatedOnDrop(ActorSystem);

impl Drop for TerminatedOnDrop {
    fn drop(&mut self) {
        self.0.terminate().wait(Duration::from_secs(10));
    }
}

fn system(name: &str) -> TerminatedOnDrop {
    TerminatedOnDrop(ActorSystem::create(name).unwrap())
}

/// Records the watched actor and flags of every `DeathWatchNotification`; with `throws` the send panics after that.
struct Watcher {
    path: ActorPath,
    throws: AtomicBool,
    notified: Mutex<Vec<(ActorRef, bool, bool)>>,
}

impl InternalActorRef for Watcher {
    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, _: AnyMessage, _: Option<ActorRef>) {}
    fn send_system(&self, msg: SystemMessage) {
        if let SystemMessage::DeathWatchNotification {
            actor,
            existence_confirmed,
            address_terminated,
        } = msg
        {
            let sent = (actor, existence_confirmed, address_terminated);
            self.notified.lock().unwrap().push(sent);
            if self.throws.load(Ordering::SeqCst) {
                panic!("send");
            }
        }
    }
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

fn watcher(name: &str) -> (Arc<Watcher>, ActorRef) {
    let root = ActorPath::root(Address::local("pekko", "dw"));
    let recorder = Arc::new(Watcher {
        path: root.new_child(name, 1),
        throws: AtomicBool::new(false),
        notified: Mutex::default(),
    });
    (recorder.clone(), ActorRef(recorder))
}

/// A cell that is never started, child of `parent`.
fn unstarted_cell(system: &ActorSystem, parent: ActorRef) -> Arc<ActorCell> {
    struct Idle;
    impl Actor for Idle {
        fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
            Ok(Handled::No)
        }
    }
    let path = parent.path().new_child("subject", 2);
    let dispatcher = system.0.dispatcher.clone();
    ActorCell::new_local(&system.0, dispatcher, Props::new(|| Idle), parent, path)
        .unwrap_or_else(|failure| panic!("{failure}"))
}

#[test]
fn every_watcher_but_the_parent_is_notified_and_watched_by_is_emptied() {
    let system = system("dw-parent");
    let (parent, parent_ref) = watcher("parent");
    let (other, other_ref) = watcher("other");
    let cell = unstarted_cell(&system.0, parent_ref.clone());
    cell.add_watcher(cell.self_ref(), parent_ref);
    cell.add_watcher(cell.self_ref(), other_ref);
    assert_eq!(cell.st.lock().unwrap().watched_by.len(), 2);

    cell.tell_watchers_we_died();

    assert!(parent.notified.lock().unwrap().is_empty());
    assert_eq!(
        *other.notified.lock().unwrap(),
        [(cell.self_ref(), true, false)]
    );
    assert!(cell.st.lock().unwrap().watched_by.is_empty());
}

#[test]
fn watched_by_is_emptied_even_when_a_send_throws() {
    let system = system("dw-finally");
    let (_, parent_ref) = watcher("parent");
    let (first, first_ref) = watcher("first");
    let (second, second_ref) = watcher("second");
    // whichever of the two the set yields first throws
    first.throws.store(true, Ordering::SeqCst);
    second.throws.store(true, Ordering::SeqCst);
    let cell = unstarted_cell(&system.0, parent_ref);
    cell.add_watcher(cell.self_ref(), first_ref);
    cell.add_watcher(cell.self_ref(), second_ref);

    let told = catch_unwind(AssertUnwindSafe(|| cell.tell_watchers_we_died()));

    assert!(told.is_err(), "what the send threw goes on to the caller");
    let sent = first.notified.lock().unwrap().len() + second.notified.lock().unwrap().len();
    assert_eq!(sent, 1, "no send follows");
    assert!(cell.st.lock().unwrap().watched_by.is_empty());
}

/// A reference that stands for one of another node: it only says so and records the order in which it was notified.
struct Remote {
    path: ActorPath,
    order: Arc<Mutex<Vec<String>>>,
    local: bool,
}

impl InternalActorRef for Remote {
    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, _: AnyMessage, _: Option<ActorRef>) {}
    fn send_system(&self, msg: SystemMessage) {
        if matches!(
            msg,
            SystemMessage::DeathWatchNotification { .. } | SystemMessage::Unwatch { .. }
        ) {
            self.order.lock().unwrap().push(self.path.name().to_owned());
        }
    }
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
    fn is_local(&self) -> bool {
        self.local
    }
}

/// `tellWatchersWeDied` (`DeathWatch.scala:144-158`): the watchers that are not local are told first (Q-DW-2: only the
/// `isLocal` hook and the order; there is no remoting).
#[test]
fn watchers_that_are_not_local_are_notified_first() {
    let system = system("dw-remote-first");
    let (_, parent_ref) = watcher("parent");
    let order = Arc::new(Mutex::new(Vec::new()));
    let root = ActorPath::root(Address::local("pekko", "dw"));
    let cell = unstarted_cell(&system.0, parent_ref);
    for (name, local) in [
        ("l1", true),
        ("r1", false),
        ("l2", true),
        ("r2", false),
        ("l3", true),
    ] {
        let one = ActorRef(Arc::new(Remote {
            path: root.new_child(name, 1),
            order: order.clone(),
            local,
        }));
        cell.add_watcher(cell.self_ref(), one);
    }

    cell.tell_watchers_we_died();

    let seen = order.lock().unwrap().clone();
    assert_eq!(seen.len(), 5);
    assert!(
        seen[..2].iter().all(|name| name.starts_with('r')),
        "{seen:?}"
    );
}

/// A watcher registered twice is one watcher (`watchedBy` is a set).
#[test]
fn a_watcher_is_notified_once() {
    let system = system("dw-set");
    let (_, parent_ref) = watcher("parent");
    let (other, other_ref) = watcher("other");
    let cell = unstarted_cell(&system.0, parent_ref);
    cell.add_watcher(cell.self_ref(), other_ref.clone());
    cell.add_watcher(cell.self_ref(), other_ref);

    cell.tell_watchers_we_died();

    assert_eq!(other.notified.lock().unwrap().len(), 1);
}

/// `watching` and `watchedBy` are walked in the order of registration (Pekko's immutable `Map` and `Set` keep it only while
/// they never held more than four entries; beyond that it states no order).
#[test]
fn watchers_are_notified_and_watched_actors_unwatched_in_registration_order() {
    let system = system("dw-order");
    let (_, parent_ref) = watcher("parent");
    let order = Arc::new(Mutex::new(Vec::new()));
    let root = ActorPath::root(Address::local("pekko", "dw"));
    let cell = unstarted_cell(&system.0, parent_ref);
    let names: Vec<String> = (0..12).map(|n| format!("n{n}")).collect();
    let others: Vec<ActorRef> = names
        .iter()
        .map(|name| {
            ActorRef(Arc::new(Remote {
                path: root.new_child(name, 1),
                order: order.clone(),
                local: true,
            }))
        })
        .collect();
    for other in &others {
        cell.add_watcher(cell.self_ref(), other.clone());
        cell.watch(other, None).unwrap();
    }

    cell.tell_watchers_we_died();
    let notified = std::mem::take(&mut *order.lock().unwrap());
    cell.unwatch_watched_actors();

    assert_eq!(notified, names);
    assert_eq!(*order.lock().unwrap(), names);
}

/// Unwatching and watching again registers last (characterization).
#[test]
fn a_watch_made_again_goes_to_the_end_of_the_order() {
    let system = system("dw-again");
    let (_, parent_ref) = watcher("parent");
    let order = Arc::new(Mutex::new(Vec::new()));
    let root = ActorPath::root(Address::local("pekko", "dw"));
    let cell = unstarted_cell(&system.0, parent_ref);
    let others = ["a", "b", "c"].map(|name| {
        ActorRef(Arc::new(Remote {
            path: root.new_child(name, 1),
            order: order.clone(),
            local: true,
        }))
    });
    for other in &others {
        cell.add_watcher(cell.self_ref(), other.clone());
        cell.watch(other, None).unwrap();
    }
    cell.rem_watcher(cell.self_ref(), others[0].clone());
    cell.add_watcher(cell.self_ref(), others[0].clone());
    cell.unwatch(&others[0]);
    cell.watch(&others[0], None).unwrap();
    order.lock().unwrap().clear();

    cell.tell_watchers_we_died();
    let notified = std::mem::take(&mut *order.lock().unwrap());
    cell.unwatch_watched_actors();

    assert_eq!(notified, ["b", "c", "a"]);
    assert_eq!(*order.lock().unwrap(), ["b", "c", "a"]);
}

/// A reference that panics where the test says: when it is stopped, when its watcher says `Unwatch`, or when an event is told to it.
/// It counts what it is told, so a test sees which steps ran after the panic.
#[derive(Default)]
struct Faulty {
    panics_on_stop: AtomicBool,
    panics_on_unwatch: AtomicBool,
    panics_on_tell: AtomicBool,
    told: Mutex<usize>,
}

struct FaultyRef(ActorPath, Arc<Faulty>);

impl InternalActorRef for FaultyRef {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, _: AnyMessage, _: Option<ActorRef>) {
        *self.1.told.lock().unwrap() += 1;
        if self.1.panics_on_tell.load(Ordering::SeqCst) {
            panic!("tell");
        }
    }
    fn send_system(&self, msg: SystemMessage) {
        if matches!(msg, SystemMessage::Unwatch { .. })
            && self.1.panics_on_unwatch.load(Ordering::SeqCst)
        {
            panic!("unwatch");
        }
    }
    fn stop(&self) {
        if self.1.panics_on_stop.load(Ordering::SeqCst) {
            panic!("stop");
        }
    }
    fn is_terminated(&self) -> bool {
        false
    }
}

fn faulty(name: &str) -> (Arc<Faulty>, ActorRef) {
    let root = ActorPath::root(Address::local("pekko", "dw"));
    let state = Arc::new(Faulty::default());
    (
        state.clone(),
        ActorRef(Arc::new(FaultyRef(root.new_child(name, 3), state))),
    )
}

/// A cell that was attached to its dispatcher, so that `unregister` finds the inhabitant it takes away.
fn registered_cell(system: &ActorSystem, parent: ActorRef) -> (Arc<ActorCell>, i64) {
    let cell = unstarted_cell(system, parent);
    let dispatcher = cell.dispatcher();
    dispatcher.register(&cell);
    let inhabitants = dispatcher.inhabitants();
    (cell, inhabitants)
}

fn the_panic_of(attempt: std::thread::Result<()>) -> String {
    let thrown = attempt.expect_err("what a step threw goes on to the caller");
    thrown.downcast_ref::<&str>().expect("a text").to_string()
}

/// `finishTerminate` (`FaultHandling.scala:196-220`) is a chain of `finally`: the parent, the watchers and the watched actors
/// are each told whatever the step before threw, the dispatcher lets the cell go, and the last thing thrown reaches the caller, as
/// in nested `finally` blocks (`a.and(b)` of `finish_terminate` keeps the error of the step that ran last).
#[test]
fn a_parent_that_panics_when_told_does_not_keep_the_watchers_and_the_dispatcher_from_the_rest() {
    let system = system("dw-finish-parent");
    let (parent, parent_ref) = watcher("parent");
    let (other, other_ref) = watcher("other");
    parent.throws.store(true, Ordering::SeqCst);
    let (cell, before) = registered_cell(&system.0, parent_ref);
    cell.add_watcher(cell.self_ref(), other_ref);

    let finished = catch_unwind(AssertUnwindSafe(|| cell.finish_terminate()));

    assert_eq!(the_panic_of(finished), "send");
    assert_eq!(
        *other.notified.lock().unwrap(),
        [(cell.self_ref(), true, false)]
    );
    assert_eq!(cell.dispatcher().inhabitants(), before - 1);
}

#[test]
fn a_watcher_that_panics_when_told_does_not_keep_the_parent_and_the_dispatcher_from_the_rest() {
    let system = system("dw-finish-watcher");
    let (parent, parent_ref) = watcher("parent");
    let (other, other_ref) = watcher("other");
    other.throws.store(true, Ordering::SeqCst);
    let (cell, before) = registered_cell(&system.0, parent_ref);
    cell.add_watcher(cell.self_ref(), other_ref);

    let finished = catch_unwind(AssertUnwindSafe(|| cell.finish_terminate()));

    assert_eq!(the_panic_of(finished), "send");
    assert_eq!(
        *parent.notified.lock().unwrap(),
        [(cell.self_ref(), true, false)],
        "the parent is told before the watchers"
    );
    assert_eq!(cell.dispatcher().inhabitants(), before - 1);
}

#[test]
fn a_watched_actor_that_panics_on_unwatch_does_not_keep_the_others_from_being_told() {
    let system = system("dw-finish-unwatch");
    let (parent, parent_ref) = watcher("parent");
    let (other, other_ref) = watcher("other");
    let (watched, watched_ref) = faulty("watched");
    watched.panics_on_unwatch.store(true, Ordering::SeqCst);
    let (cell, before) = registered_cell(&system.0, parent_ref);
    cell.add_watcher(cell.self_ref(), other_ref);
    cell.watch(&watched_ref, None).unwrap();

    let finished = catch_unwind(AssertUnwindSafe(|| cell.finish_terminate()));

    assert_eq!(the_panic_of(finished), "unwatch");
    assert_eq!(parent.notified.lock().unwrap().len(), 1);
    assert_eq!(other.notified.lock().unwrap().len(), 1);
    assert_eq!(cell.dispatcher().inhabitants(), before - 1);
}

/// `handleInvokeFailure`'s `catch` (`FaultHandling.scala:235-244`): `try children.foreach(stop) finally finishTerminate()`. A child that
/// panics when it is stopped still lets the actor finish terminating, and what it threw reaches the caller after the cleanup.
#[test]
fn a_child_that_panics_when_stopped_does_not_keep_an_emergency_stop_from_finishing_the_termination()
{
    let system = system("dw-emergency-child");
    let (parent, parent_ref) = watcher("parent");
    let (child, child_ref) = faulty("child");
    child.panics_on_stop.store(true, Ordering::SeqCst);
    let (cell, before) = registered_cell(&system.0, parent_ref);
    cell.init_child("child", child_ref);

    let stopped = catch_unwind(AssertUnwindSafe(|| {
        cell.emergency_stop(
            &Failure::panicked(Box::new("first")),
            Failure::panicked(Box::new("second")),
        )
    }));

    assert_eq!(the_panic_of(stopped), "stop");
    assert_eq!(
        parent.notified.lock().unwrap().len(),
        1,
        "finishTerminate ran"
    );
    assert_eq!(cell.dispatcher().inhabitants(), before - 1);
    assert!(cell.children.lock().unwrap().children().is_empty());
}

#[test]
fn a_finish_terminate_that_panics_in_an_emergency_stop_still_clears_what_the_cell_held() {
    let system = system("dw-emergency-finish");
    let (parent, parent_ref) = watcher("parent");
    parent.throws.store(true, Ordering::SeqCst);
    let (_, child_ref) = faulty("child");
    let (cell, before) = registered_cell(&system.0, parent_ref);
    cell.init_child("child", child_ref);
    assert_eq!(cell.children.lock().unwrap().children().len(), 1);

    let stopped = catch_unwind(AssertUnwindSafe(|| {
        cell.emergency_stop(
            &Failure::panicked(Box::new("first")),
            Failure::panicked(Box::new("second")),
        )
    }));

    assert_eq!(the_panic_of(stopped), "send");
    assert_eq!(cell.dispatcher().inhabitants(), before - 1);
    assert!(cell.children.lock().unwrap().children().is_empty());
}

/// Both steps of an emergency stop panic: the child when it is stopped and the parent when it is told. As in `try ... finally`, what the
/// last step (`finishTerminate`) threw reaches the caller, and the panic of the stop of the children is dropped.
#[test]
fn when_both_steps_of_an_emergency_stop_panic_the_last_one_reaches_the_caller() {
    let system = system("dw-emergency-both");
    let (parent, parent_ref) = watcher("parent");
    parent.throws.store(true, Ordering::SeqCst);
    let (child, child_ref) = faulty("child");
    child.panics_on_stop.store(true, Ordering::SeqCst);
    let (cell, _) = registered_cell(&system.0, parent_ref);
    cell.init_child("child", child_ref);

    let stopped = catch_unwind(AssertUnwindSafe(|| {
        cell.emergency_stop(
            &Failure::panicked(Box::new("first")),
            Failure::panicked(Box::new("second")),
        )
    }));

    assert_eq!(the_panic_of(stopped), "send");
}

/// Two steps panic: the parent when told, and a watched actor when it is told `Unwatch`, which runs last. As in nested `finally`
/// blocks, what the last step threw is what reaches the caller, and the earlier panic is dropped.
#[test]
fn when_two_steps_of_finish_terminate_panic_the_last_one_reaches_the_caller() {
    let system = system("dw-finish-two");
    let (parent, parent_ref) = watcher("parent");
    parent.throws.store(true, Ordering::SeqCst);
    let (watched, watched_ref) = faulty("watched");
    watched.panics_on_unwatch.store(true, Ordering::SeqCst);
    let (cell, before) = registered_cell(&system.0, parent_ref);
    cell.watch(&watched_ref, None).unwrap();

    let finished = catch_unwind(AssertUnwindSafe(|| cell.finish_terminate()));

    assert_eq!(the_panic_of(finished), "unwatch");
    assert_eq!(
        parent.notified.lock().unwrap().len(),
        1,
        "the parent was told"
    );
    assert_eq!(cell.dispatcher().inhabitants(), before - 1);
}

/// `ActorCell.publish` (`ActorCell.scala:747-750`) swallows what a subscriber throws; so does the report of a dispatch failure.
#[test]
fn a_subscriber_that_panics_does_not_stop_the_publication_of_a_supervision_error() {
    let system = system("dw-publish-unguarded");
    let (_, parent_ref) = watcher("parent");
    let (subscriber, subscriber_ref) = faulty("subscriber");
    subscriber.panics_on_tell.store(true, Ordering::SeqCst);
    system
        .0
        .event_stream()
        .subscribe(&subscriber_ref, Channel::Error);
    let cell = unstarted_cell(&system.0, parent_ref);

    cell.publish_caused_error(None, Some("reported".to_owned()), Activity::PostStop);

    assert_eq!(*subscriber.told.lock().unwrap(), 1);
}

#[test]
fn a_subscriber_that_panics_does_not_stop_the_report_of_a_dispatch_failure() {
    let system = system("dw-report-dispatch");
    let (subscriber, subscriber_ref) = faulty("subscriber");
    subscriber.panics_on_tell.store(true, Ordering::SeqCst);
    let events = system.0.event_stream();
    events.subscribe(&subscriber_ref, Channel::Error);
    let event = ErrorEvent {
        cause: None,
        log_source: "source".to_owned(),
        log_class: "class".to_owned(),
        message: Some("reported".to_owned()),
        activity: Activity::PostStop,
    };

    report_dispatch_failure(events, event);

    assert_eq!(*subscriber.told.lock().unwrap(), 1);
}
