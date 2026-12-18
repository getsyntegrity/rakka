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
                throw(Throwable::illegal_state("send"));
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
