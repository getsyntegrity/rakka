// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/routing/SmallestMailbox.scala and actor/RepointableActorRef.scala (Apache-2.0).
//! The internal mailbox view (`Q-RT-4`): what `SmallestMailbox` and the resizers read from a routee's cell. Integration: real
//! actors, mailboxes and dispatcher; in the crate because the view is internal.

use super::async_creation_tests::{Fixture, wait_until};
use crate::actor::actor_ref::ActorRef;
use crate::actor::failure::Failure;
use crate::actor::fault::{Throwable, throw};
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use crate::actor::system::ActorSystem;
use crate::dispatch::mailbox_view::MailboxView;
use crate::dispatch::sysmsg::SystemMessage;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Hold {
    entered: AtomicBool,
    released: AtomicBool,
}

/// Holds its turn on "hold" until released.
struct Worker(Arc<Hold>);

impl Actor for Worker {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.downcast_ref::<&str>() == Some(&"hold") {
            self.0.entered.store(true, SeqCst);
            wait_until("the release", || self.0.released.load(SeqCst));
        }
        Ok(Handled::Yes)
    }
}

struct Scene {
    system: ActorSystem,
    worker: ActorRef,
    hold: Arc<Hold>,
}

impl Scene {
    fn new() -> Scene {
        let system = ActorSystem::create("view").unwrap();
        let hold = Arc::new(Hold::default());
        let props = {
            let hold = hold.clone();
            Props::new(move || Worker(hold.clone()))
        };
        let worker = system.actor_of_named(props, "w").unwrap();
        let scene = Scene {
            system,
            worker,
            hold,
        };
        scene.wait_for("the start", |view| is_idle(view, false));
        scene
    }

    fn view(&self) -> MailboxView {
        self.worker.view_mailbox().expect("an actor has a mailbox")
    }

    fn wait_for(&self, what: &str, condition: impl Fn(&MailboxView) -> bool) {
        wait_until(what, || condition(&self.view()));
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        self.hold.released.store(true, SeqCst);
        self.system.terminate().wait(Duration::from_secs(5));
    }
}

/// Started, no turn, and suspended or not as said.
fn is_idle(view: &MailboxView, suspended: bool) -> bool {
    view.cell
        .as_ref()
        .is_some_and(|cell| !cell.is_scheduled && cell.is_suspended == suspended)
}

/// `(has messages, number, is scheduled, is suspended, current message)` of a started actor.
fn reads(view: MailboxView) -> (bool, usize, bool, bool, Option<String>) {
    let cell = view.cell.expect("a started actor");
    let current = cell
        .current_message
        .map(|message| (*message.downcast_ref::<&str>().expect("a string")).to_owned());
    (
        view.has_messages,
        view.number_of_messages,
        cell.is_scheduled,
        cell.is_suspended,
        current,
    )
}

#[test]
fn an_idle_actor_has_no_message_no_turn_and_no_current_message() {
    let scene = Scene::new();
    assert_eq!(reads(scene.view()), (false, 0, false, false, None));
}

#[test]
fn a_busy_actor_shows_its_current_message_and_what_waits_behind_it() {
    let scene = Scene::new();
    scene.worker.tell("hold", None);
    wait_until("the held message", || scene.hold.entered.load(SeqCst));
    scene.worker.tell("a", None);
    scene.worker.tell("b", None);
    let held = Some("hold".to_owned());
    assert_eq!(reads(scene.view()), (true, 2, true, false, held));
    scene.hold.released.store(true, SeqCst);
    scene.wait_for("the end of the turns", |view| {
        !view.has_messages && is_idle(view, false)
    });
    // a message processed successfully is no longer the current one
    assert_eq!(reads(scene.view()), (false, 0, false, false, None));
}

#[test]
fn a_suspended_actor_keeps_its_messages_and_says_it_is_suspended() {
    let scene = Scene::new();
    scene.worker.send_system(SystemMessage::Suspend);
    scene.wait_for("the suspension", |view| is_idle(view, true));
    scene.worker.tell("a", None);
    assert_eq!(reads(scene.view()), (true, 1, false, true, None));
    scene
        .worker
        .send_system(SystemMessage::Resume { cause: None });
    scene.wait_for("the resumed turn", |view| {
        !view.has_messages && is_idle(view, false)
    });
}

/// Fails every message it gets.
struct Failing;

impl Actor for Failing {
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::illegal_state("failing on purpose"))
    }
}

/// Creates a `Failing` child and holds its decision about the child's failure until released, then resumes it.
struct HoldingSupervisor {
    decision: Arc<Hold>,
    child: Sender<ActorRef>,
}

impl Actor for HoldingSupervisor {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let decision = self.decision.clone();
        OneForOneStrategy::new(-1, move |_: &Failure| {
            wait_until("the decision", || decision.released.load(SeqCst));
            Directive::Resume
        })
        .into()
    }

    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = ctx
            .actor_of_named(Props::new(|| Failing), "failing")
            .unwrap();
        self.child.send(child).unwrap();
        Ok(())
    }
}

/// `ActorCell.currentMessage` is kept when processing it fails: the suspended actor still shows it.
#[test]
fn an_actor_suspended_after_a_failure_still_shows_the_message_that_failed() {
    let scene = Scene::new();
    let (born, child) = channel();
    let born = Mutex::new(born);
    let decision = scene.hold.clone();
    let supervisor = Props::new(move || HoldingSupervisor {
        decision: decision.clone(),
        child: born.lock().unwrap().clone(),
    });
    scene.system.actor_of_named(supervisor, "holding").unwrap();
    let child = child.recv_timeout(Duration::from_secs(5)).expect("a child");
    child.tell("boom", None);
    let view = || child.view_mailbox().expect("an actor has a mailbox");
    wait_until("the suspension", || is_idle(&view(), true));
    let failed = Some("boom".to_owned());
    assert_eq!(reads(view()), (false, 0, false, true, failed));
}

#[test]
fn a_stopped_actor_has_no_message_is_not_suspended_and_has_no_current_message() {
    let scene = Scene::new();
    scene.system.stop(&scene.worker);
    wait_until("the stop", || scene.worker.is_terminated());
    scene.wait_for("the closed mailbox", |view| is_idle(view, false));
    assert_eq!(reads(scene.view()), (false, 0, false, false, None));
}

#[test]
fn a_reference_without_a_cell_has_no_view() {
    let scene = Scene::new();
    assert!(scene.system.dead_letters().view_mailbox().is_none());
}

/// `RepointableActorRef.hasMessages`/`numberOfMessages` (`RepointableActorRef.scala:309-317`): before the real cell exists
/// the reads are those of the unstarted queue, and there is no actor cell.
#[test]
fn a_child_that_has_not_started_shows_only_what_is_queued_for_it() {
    let fixture = Fixture::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let child = Arc::new(Mutex::new(None));
    let parent = fixture.actor("p", {
        let (seen, child) = (seen.clone(), child.clone());
        move |ctx| {
            let created = ctx
                .cell
                .attach_child(Props::new(|| Worker(Arc::default())), Some("c"), true)
                .unwrap();
            let read = |reference: &ActorRef| {
                let view = reference.view_mailbox().expect("a view");
                (
                    view.has_messages,
                    view.number_of_messages,
                    view.cell.is_none(),
                )
            };
            seen.lock().unwrap().push(read(&created));
            created.tell("a", None);
            created.tell("b", None);
            seen.lock().unwrap().push(read(&created));
            *child.lock().unwrap() = Some(created);
        }
    });
    parent.tell("go".to_owned(), None);
    fixture.executor.run_until_idle();
    assert_eq!(*seen.lock().unwrap(), [(false, 0, true), (true, 2, true)]);
    let child = child.lock().unwrap().take().expect("the child");
    let view = child.view_mailbox().expect("a view");
    assert_eq!(reads(view), (false, 0, false, false, None));
}
