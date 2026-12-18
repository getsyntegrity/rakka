// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala:312-316 and ChildrenContainer.scala:106-108,205-206 (Apache-2.0).
//! `makeChild` looks at `isTerminating` and reserves the name as two separate accesses to the children (AC-REF-009.2). A cell
//! that starts to terminate in between makes `actorOf` throw what `reserveChild` throws. Only a race reaches this, so the
//! test stands in that gap: a hook, absent outside the tests, runs there on the thread that creates the child.

use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::ActorCell;
use crate::actor::ErrorClass;
use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::system::ActorSystem;

const WAIT: Duration = Duration::from_secs(10);

type Hook = Box<dyn FnOnce(&ActorCell)>;

thread_local! {
    static BETWEEN_THE_CHECK_AND_THE_RESERVATION: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

/// Runs, once, what the current thread asked to happen to `parent` between the two accesses.
pub(super) fn between_check_and_reservation(parent: &ActorCell) {
    if let Some(hook) = BETWEEN_THE_CHECK_AND_THE_RESERVATION.take() {
        hook(parent);
    }
}

struct Idle;

impl Actor for Idle {
    fn receive(
        &mut self,
        _context: &mut ActorContext,
        _message: &AnyMessage,
    ) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

/// Stays in `post_stop` until it is released, so that its parent keeps waiting for it.
struct StopsWhenReleased {
    started: Sender<()>,
    release: Arc<Mutex<Receiver<()>>>,
}

impl Actor for StopsWhenReleased {
    fn pre_start(&mut self, _context: &mut ActorContext) -> Result<(), Failure> {
        self.started.send(()).unwrap();
        Ok(())
    }

    fn receive(
        &mut self,
        _context: &mut ActorContext,
        _message: &AnyMessage,
    ) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }

    fn post_stop(&mut self, _context: &mut ActorContext) -> Result<(), Failure> {
        // a failed test releases it too, when the sender is dropped
        let _ = self.release.lock().unwrap().recv_timeout(WAIT);
        Ok(())
    }
}

/// `system.actorOf(props, "kid")` whose parent, `/user`, goes through `change` after the check that it is not terminating.
fn refusal_of_a_creation_overtaken_by(
    system: &ActorSystem,
    change: impl FnOnce(&ActorCell) + 'static,
) -> (ErrorClass, String) {
    BETWEEN_THE_CHECK_AND_THE_RESERVATION.set(Some(Box::new(change)));
    let refused = system
        .actor_of_named(Props::new(|| Idle), "kid")
        .expect_err("the parent no longer takes names");
    (refused.class(), refused.message().to_owned())
}

/// What Pekko 2.0.0 throws from `reserveChild` in the state `case` (`oracle/run.sh child-reservation-all`).
fn recorded_refusal(case: &str) -> (ErrorClass, String) {
    let golden = include_str!("../../../../cases/oracle-only/child-reservation.golden");
    let line = golden.lines().find(|line| line.starts_with(case)).unwrap();
    let (_, thrown) = line.split_once(" -> ").unwrap();
    let message = thrown
        .strip_prefix("java.lang.IllegalStateException: ")
        .unwrap();
    (ErrorClass::IllegalState, message.to_owned())
}

#[test]
fn actor_of_overtaken_by_a_termination_that_waits_for_a_child_says_terminating() {
    let system = ActorSystem::create("reserve-while-terminating").unwrap();
    let (started, has_started) = channel();
    let (release, released) = channel();
    let released = Arc::new(Mutex::new(released));
    let slow = move || StopsWhenReleased {
        started: started.clone(),
        release: released.clone(),
    };
    system.actor_of_named(Props::new(slow), "slow").unwrap();
    has_started.recv_timeout(WAIT).unwrap();

    let termination = system.clone();
    let refused = refusal_of_a_creation_overtaken_by(&system, move |user| {
        let _ = termination.terminate();
        let deadline = Instant::now() + WAIT;
        while !user.children.lock().unwrap().is_terminating() {
            assert!(
                Instant::now() < deadline,
                "/user never started to terminate"
            );
            std::thread::yield_now();
        }
    });

    assert_eq!(refused, recorded_refusal("RSV-01 "));
    release.send(()).unwrap();
    system.terminate().wait(WAIT).unwrap().unwrap();
}

#[test]
fn actor_of_overtaken_by_a_completed_termination_says_already_terminated() {
    let system = ActorSystem::create("reserve-after-terminated").unwrap();

    let termination = system.clone();
    let refused = refusal_of_a_creation_overtaken_by(&system, move |_| {
        termination.terminate().wait(WAIT).unwrap().unwrap();
    });

    assert_eq!(refused, recorded_refusal("RSV-02 "));
}
