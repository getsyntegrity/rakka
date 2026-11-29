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
        fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> bool {
            false
        }
    }
    let path = parent.path().new_child("subject", 2);
    let dispatcher = system.0.dispatcher.clone();
    ActorCell::new_local(&system.0, dispatcher, Props::new(|| Idle), parent, path)
        .unwrap_or_else(|thrown| throw(thrown))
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
    let (throwing, throwing_ref) = watcher("throwing");
    let (later, later_ref) = watcher("later");
    throwing.throws.store(true, Ordering::SeqCst);
    let cell = unstarted_cell(&system.0, parent_ref);
    cell.add_watcher(cell.self_ref(), throwing_ref);
    cell.add_watcher(cell.self_ref(), later_ref);

    let told = catch_unwind(AssertUnwindSafe(|| cell.tell_watchers_we_died()));

    assert!(told.is_err(), "what the send threw goes on to the caller");
    assert_eq!(throwing.notified.lock().unwrap().len(), 1);
    assert!(later.notified.lock().unwrap().is_empty(), "no send follows");
    assert!(cell.st.lock().unwrap().watched_by.is_empty());
}
