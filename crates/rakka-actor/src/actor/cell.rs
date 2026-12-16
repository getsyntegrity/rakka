// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala, actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala, actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala, actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala (Apache-2.0).
//! `ActorCell`: the engine behind a local actor — mailbox, system-message processing, children,
//! death watch and the termination sequence. Follows `ActorCell.scala` and `dungeon/*`.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::actor::ActorPath;
use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::behavior::{
    Behavior, BehaviorStack, CurrentReceive, Entry as StackedBehavior, NoActorYet,
};
use crate::actor::children::{Children, SuspendReason};
use crate::actor::deployment::{dispatcher_id, select_dispatcher, warn_about_ignored_router};
use crate::actor::fault::{NO_STACK_TRACE, Throwable, throw};
use crate::actor::props::{
    Actor, ActorContext, ActorIdentity, AnyMessage, DeployedDispatcher, Identify, Kill, PoisonPill,
    Props,
};
use crate::actor::receive_timeout::{ReceiveTimeout, ReceiveTimer, influences_receive_timeout};
use crate::actor::repointable::{PushPolicy, RepointableActorRef};
use crate::actor::supervision::{
    ChildRestartStats, Directive, SupervisedChildren, SupervisorStrategy,
};
use crate::actor::system::SystemInner;
use crate::actor::validate_path_element;
use crate::actor::watching::{CustomTermination, InsertionOrdered, check_watching_same};
use crate::actor::{ActorError, ConfigurationError, ErrorClass};
use crate::dispatch::dispatcher::Dispatcher;
use crate::dispatch::dispatcher::Rejected;
use crate::dispatch::dispatchers::DispatcherError;
use crate::dispatch::mailbox_close::enqueue_unless_closed;
use crate::dispatch::mailbox_status::MailboxStatus;
use crate::dispatch::mailbox_view::{ActorCellView, MailboxView};
use crate::dispatch::message_queue::{Envelope, MessageQueue, UnboundedMailbox};
use crate::dispatch::queue_semantics::MessageQueueSemantics;
use crate::dispatch::sysmsg::{DeliveryState, Failed, SystemMessage, Terminated};
use crate::dispatch::system_queue::SystemQueue;
use crate::event::{DebugEvent, ErrorEvent, EventStream, WarningEvent, report_dispatch_failure};
use crate::util::helpers::base64_append;

/// The instance a factory made and the one it replaces, or what the factory threw and the one it was to replace.
type Made = Result<
    (Box<dyn Actor>, Option<Box<dyn Actor>>),
    (Box<dyn std::any::Any + Send>, Option<Box<dyn Actor>>),
>;

#[derive(Default)]
struct CellState {
    actor: Option<Box<dyn Actor>>,
    /// `behaviorStack`
    behaviors: BehaviorStack,
    /// `clazz(actor)` of the current instance, kept while the instance is taken out to run a callback; `None` without an instance
    actor_class: Option<&'static str>,
    /// `watching`: the watched actors, with the message of a `watch_with` (`None`: a `Terminated` is delivered)
    watching: InsertionOrdered<Option<CustomTermination>>,
    /// `watchedBy`
    watched_by: InsertionOrdered<()>,
    /// `terminatedQueued`: a `Terminated` that was put in our mailbox and not delivered yet, with what is delivered in its place;
    /// `unwatch` cancels it.
    terminated_queued: HashMap<ActorRef, Option<CustomTermination>>,
    /// `_failed`
    failed: FailedInfo,
    /// `currentMessage`: what `preRestart` is told and `context.sender()` reads. Only a successful user message, a restart and the end
    /// of the instance forget it: a failed one is kept across `Resume`, and a child's `Failed` stays after it was handled.
    current: Option<Envelope>,
    /// the instance a restart replaced: Pekko keeps it in `_actor` until the factory has produced the new one
    replaced_actor: Option<Box<dyn Actor>>,
    /// the cause of a `Recreate` that waits for the children to die (`Recreation(cause)`)
    recreate_cause: Option<Throwable>,
    /// `ChildRestartStats` of the children this actor supervises, by child
    restart_stats: std::collections::HashMap<ActorRef, ChildRestartStats>,
    /// `sysmsgStash`: system messages deferred while the cell is suspended or waits for its children to die, oldest first
    deferred: Vec<SystemMessage>,
}

/// `FaultHandling.FailedInfo`: what a cell remembers of its own failure.
#[derive(Default)]
pub(crate) enum FailedInfo {
    #[default]
    NotFailed,
    /// `FailedRef(perpetrator)`: a failure waits for its decision, or the actor is terminating. The perpetrator is the child whose failure
    /// was escalated, the one child that gets the cause back on `Resume`; `None` stands for `self`.
    FailedRef(Option<ActorRef>),
    /// a restart failed. Never cleared: no later restart calls `preRestart`, and `Resume` with a cause restarts
    FailedFatally,
}

impl FailedInfo {
    pub(crate) fn is_failed(&self) -> bool {
        matches!(self, Self::FailedRef(_))
    }
    fn perpetrator(&self) -> Option<ActorRef> {
        match self {
            Self::FailedRef(perpetrator) => perpetrator.clone(),
            _ => None,
        }
    }
    pub(crate) fn set_failed(&mut self, perpetrator: Option<ActorRef>) {
        if !matches!(self, Self::FailedFatally) {
            *self = Self::FailedRef(perpetrator);
        }
    }
    pub(crate) fn clear_failed(&mut self) {
        if self.is_failed() {
            *self = Self::NotFailed;
        }
    }
}

/// What a callback threw: a [`Throwable`] payload, or an ordinary panic reported as a `RuntimeException`.
pub(crate) fn throwable_of(payload: Box<dyn std::any::Any + Send>) -> Throwable {
    match payload.downcast::<Throwable>() {
        Ok(t) => *t,
        Err(p) => {
            let msg = p
                .downcast_ref::<&str>()
                .map(|m| m.to_string())
                .or_else(|| p.downcast_ref::<String>().cloned());
            drop_guarded(p);
            Throwable::new("java.lang.RuntimeException", msg.as_deref())
        }
    }
}

/// Drops a value of the user (an instance, the current message, a strategy, a panic payload): a panic of its `Drop` stops here, once the
/// panic hook has reported it, so it cannot cut a transition of the cell short. Never call it with a lock of the cell held.
pub(crate) fn drop_guarded<T>(value: T) {
    let _ = catch_unwind(AssertUnwindSafe(|| drop(value)));
}

/// What Pekko 2.0.0 on JDK 17 says when a constructor reads `actor.receive` before there is an actor.
const NO_RECEIVE_YET: &str = "Cannot invoke \"org.apache.pekko.actor.Actor.receive()\" because the return value of \
                              \"org.apache.pekko.actor.ActorCell.actor()\" is null";

/// Drops behaviors one guard each: two captures that panic under one guard would abort the process.
fn drop_each(behaviors: Vec<StackedBehavior>) {
    behaviors.into_iter().for_each(drop_guarded);
}

/// The user queue a new cell gets.
enum NewMailbox {
    /// What the selected type created, and the requirement of the actor that queue does not satisfy (`Dispatch.init`).
    Created {
        queue: Box<dyn MessageQueue>,
        unmet: Option<(MessageQueueSemantics, &'static str)>,
    },
    /// `initWithFailure`: a default queue, for a cell whose `Create` carries this failure.
    Replacement(Throwable),
}

impl NewMailbox {
    /// `createMailbox` runs the user's code (`MailboxType::create` and what the queue says about itself): what it throws is returned.
    fn created_for(props: &Props, system: &SystemInner) -> Result<NewMailbox, Throwable> {
        // AssertUnwindSafe: the cell does not exist yet, so nothing of it can be half-written; a queue that was already made is
        // dropped by the unwind. `props` and the dead letters reference are only read; what the user's mailbox type shares
        // between its calls is its own to keep consistent.
        catch_unwind(AssertUnwindSafe(|| {
            let queue = props.new_message_queue(&system.dead_letters);
            let unmet = props.unmet_queue_requirement(&*queue);
            NewMailbox::Created { queue, unmet }
        }))
        .map_err(throwable_of)
    }
}

pub(crate) struct ActorCell {
    pub(crate) path: ActorPath,
    pub(crate) system: Arc<SystemInner>,
    parent: ActorRef,
    /// `_props`: replaced by [`Props::terminated`] when the actor terminates
    props: Mutex<Props>,
    /// the dispatcher this actor's mailbox runs on (`internal-dispatcher` for guardians)
    dispatcher: Arc<Dispatcher>,
    me: Weak<ActorCell>,
    /// what the actor knows as `self` when it is not the cell's own reference: the `RepointableActorRef` of an actor made by `actorOf`
    outer: Mutex<Option<ActorRef>>,
    /// the atomic mailbox state (Open/Closed, Scheduled, suspend count)
    status: MailboxStatus,
    system_queue: SystemQueue<SystemMessage>,
    /// the user messages (`Mailbox.messageQueue`): `UnboundedMailbox` unless `Props::with_mailbox` chose another queue
    queue: Box<dyn MessageQueue>,
    children: Mutex<Children>,
    name_counter: AtomicU64,
    st: Mutex<CellState>,
    pub(crate) receive_timer: ReceiveTimer,
}

/// The class of the dispatcher that reports a rejected registration (`getClass.getName`).
const DISPATCHER_CLASS: &str = "org.apache.pekko.dispatch.Dispatcher";
/// `classOf[Actor]`, what `clazz(actor)` answers while the cell has no instance (before `Create`, after termination).
const ACTOR_CLASS: &str = "org.apache.pekko.actor.Actor";

/// `clazz(actor)`: the class of the cell's instance, or `Actor` when there is none.
fn reporter_class(instance_class: Option<&'static str>) -> String {
    instance_class.unwrap_or(ACTOR_CLASS).to_owned()
}

/// `getClass.getName` of a message, for `PreRestartException`: strings and the messages below; any other type is `?` (Q-CELL-6).
fn message_class(message: &AnyMessage) -> &'static str {
    match () {
        _ if message.is::<&str>() || message.is::<String>() => "java.lang.String",
        _ if message.is::<Kill>() => "org.apache.pekko.actor.Kill$",
        _ if message.is::<ActorIdentity>() => "org.apache.pekko.actor.ActorIdentity",
        _ if message.is::<Terminated>() => "org.apache.pekko.actor.Terminated",
        _ if message.is::<Failed>() => "org.apache.pekko.dispatch.sysmsg.Failed",
        _ if message.is::<ReceiveTimeout>() => "org.apache.pekko.actor.ReceiveTimeout",
        _ => "?",
    }
}

/// The text `logFailure` publishes: `getMessage` of the failure, or of its cause when it is an `ActorInitializationException`
/// that has one (looking through the wrapper of a reflective call).
fn logged_message(failure: &Throwable) -> Option<String> {
    let cause = match &failure.cause {
        Some(cause) if failure.is_a("org.apache.pekko.actor.ActorInitializationException") => cause,
        _ => return failure.message.clone(),
    };
    match &cause.cause {
        Some(target) if cause.is_a("java.lang.reflect.InvocationTargetException") => {
            target.message.clone()
        }
        _ => cause.message.clone(),
    }
}

/// `Logging.stackTraceFor` for a `NoStackTrace` exception: its class and message. The other form is a JVM stack trace, which a
/// failure here does not have: nothing is appended (Q-SUP-14).
fn no_stack_trace_text(failure: &Throwable) -> String {
    let without_stack_trace = [
        "scala.util.control.NoStackTrace",
        "org.apache.pekko.actor.ActorKilledException",
        "org.apache.pekko.actor.DeathPactException",
    ];
    if !without_stack_trace.iter().any(|class| failure.is_a(class)) {
        return String::new();
    }
    let message = failure.message.as_deref().unwrap_or("null");
    format!(" ({}: {message})", failure.class)
}

/// `new RejectedExecutionException`.
fn rejected_execution() -> Throwable {
    Throwable::new("java.util.concurrent.RejectedExecutionException", None)
}

/// `LocalActorRef`.
pub(crate) struct LocalActorRef(pub Arc<ActorCell>);

impl InternalActorRef for LocalActorRef {
    fn path(&self) -> &ActorPath {
        &self.0.path
    }
    fn tell(&self, msg: AnyMessage, sender: Option<ActorRef>) {
        self.0.enqueue_user(Envelope {
            message: msg,
            sender,
        });
    }
    fn send_system(&self, msg: SystemMessage) {
        self.0.system_dispatch(msg);
    }
    fn stop(&self) {
        self.0.system_dispatch(SystemMessage::Terminate);
    }
    fn parent(&self) -> Option<ActorRef> {
        Some(self.0.parent.clone())
    }
    fn view_mailbox(&self) -> Option<MailboxView> {
        Some(self.0.view_mailbox())
    }
    fn single_child(&self, name: &str) -> Option<ActorRef> {
        self.0.child(name)
    }
    fn children(&self) -> Vec<ActorRef> {
        self.0.children()
    }
    #[cfg(test)]
    fn attach_child_for_tests(&self, props: Props, name: &str) -> Result<ActorRef, ActorError> {
        self.0.attach_child(props, Some(name), true)
    }
    #[cfg(test)]
    fn mailbox_view(&self) -> String {
        self.0.mailbox_view()
    }
    #[cfg(test)]
    fn has_system_messages(&self) -> bool {
        self.0.has_system_messages()
    }
    #[cfg(test)]
    fn is_failed(&self) -> bool {
        self.0.st.lock().unwrap().failed.is_failed()
    }
    fn is_terminated(&self) -> bool {
        self.0.status.is_closed()
    }
}

/// `ActorCell.newUid()`: a random non-zero uid (splitmix64 over a counter, seeded from the clock).
pub(crate) fn new_uid() -> i32 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    static SEED: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let seed = *SEED.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678_9ABC_DEF0)
    });
    loop {
        let mut z = COUNTER
            .fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed)
            .wrapping_add(seed);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if z as i32 != 0 {
            return z as i32;
        }
    }
}

/// `Dispatchers.DefaultDispatcherId`: the dispatcher every actor runs on until `Props` can select another one.
pub(crate) const DEFAULT_DISPATCHER_ID: &str = "pekko.actor.default-dispatcher";

/// How the real cell of an asynchronously created actor is made (`newCell`): the system, the actor's props, its parent, its path and the
/// reference it knows as its own. `Err` is the exception Pekko's constructor or `init` would throw.
pub(crate) type CellMaker = fn(
    &Arc<SystemInner>,
    Props,
    ActorRef,
    ActorPath,
    &ActorRef,
) -> Result<Arc<ActorCell>, Throwable>;

impl ActorCell {
    /// Creates the cell and its `LocalActorRef` (`ActorCell.init`): `Create` is queued first,
    /// then the parent is told to supervise. Nothing runs until [`ActorCell::start`]. `Err` is what the user's mailbox type threw.
    pub(crate) fn new_local(
        system: &Arc<SystemInner>,
        dispatcher: Arc<Dispatcher>,
        props: Props,
        parent: ActorRef,
        path: ActorPath,
    ) -> Result<Arc<ActorCell>, Throwable> {
        match NewMailbox::created_for(&props, system) {
            Ok(mailbox) => Ok(Self::build(
                system, dispatcher, props, parent, path, None, mailbox,
            )),
            Err(thrown) => {
                // these may be the last props: a panic of their `Drop` would skip the caller's release of the child name
                drop_guarded(props);
                Err(thrown)
            }
        }
    }

    /// `newCell` of a `RepointableActorRef`: `init(sendSupervise = false)` (the supervisor was told when the reference was made) and
    /// `outer` is the reference the actor knows as its own.
    pub(crate) fn new_repointed(
        system: &Arc<SystemInner>,
        dispatcher: Arc<Dispatcher>,
        props: Props,
        parent: ActorRef,
        path: ActorPath,
        outer: ActorRef,
    ) -> Result<Arc<ActorCell>, Throwable> {
        let mailbox = NewMailbox::created_for(&props, system)?;
        Ok(Self::build(
            system,
            dispatcher,
            props,
            parent,
            path,
            Some(outer),
            mailbox,
        ))
    }

    /// `initWithFailure(failure)`: the replacement for a cell that could not be made. It runs on the system's default dispatcher with
    /// an unbounded mailbox, and its only message is `Create` carrying `ActorInitializationException(self, "failure while creating
    /// ActorCell", failure)`, whose cause is `failure`; the supervisor was already told about the actor when the reference was made.
    pub(crate) fn new_with_failure(
        system: &Arc<SystemInner>,
        props: Props,
        parent: ActorRef,
        path: ActorPath,
        outer: ActorRef,
        failure: Throwable,
    ) -> Arc<ActorCell> {
        let initialization_failure = Throwable::new(
            "org.apache.pekko.actor.ActorInitializationException",
            Some(&format!("{path}: failure while creating ActorCell")),
        )
        .with_cause(failure)
        .of_actor(outer.clone());
        Self::build(
            system,
            system.dispatcher.clone(),
            props,
            parent,
            path,
            Some(outer),
            NewMailbox::Replacement(initialization_failure),
        )
    }

    fn build(
        system: &Arc<SystemInner>,
        dispatcher: Arc<Dispatcher>,
        props: Props,
        parent: ActorRef,
        path: ActorPath,
        outer: Option<ActorRef>,
        mailbox: NewMailbox,
    ) -> Arc<ActorCell> {
        // the replacement of a cell that could not be made always has the default unbounded mailbox
        let (queue, unmet, creation_failure) = match mailbox {
            NewMailbox::Created { queue, unmet } => (queue, unmet, None),
            NewMailbox::Replacement(failure) => (UnboundedMailbox.create(), None, Some(failure)),
        };
        let cell = Arc::new_cyclic(|me| ActorCell {
            path,
            system: system.clone(),
            parent: parent.clone(),
            props: Mutex::new(props),
            dispatcher,
            me: me.clone(),
            outer: Mutex::new(outer.clone()),
            status: {
                let status = MailboxStatus::new();
                status.set_as_scheduled(); // not attached yet: nothing runs before `start`
                status
            },
            system_queue: SystemQueue::new(),
            queue,
            children: Mutex::new(Children::Empty),
            name_counter: AtomicU64::new(0),
            st: Mutex::new(CellState::default()),
            receive_timer: ReceiveTimer::default(),
        });
        // `Dispatch.init`: an unmet queue requirement is a failure delayed into `Create`
        let creation_failure = creation_failure.or_else(|| {
            let (required, got) = unmet?;
            let me = cell.self_ref();
            let failure = Throwable::new(
                "org.apache.pekko.actor.ActorInitializationException",
                Some(&format!(
                    "{}: Actor [{me:?}] requires mailbox type [{required}] got [{got}]",
                    cell.path
                )),
            );
            Some(failure.of_actor(me))
        });
        assert!(
            cell.system_queue
                .enqueue(SystemMessage::Create(creation_failure))
                .is_ok(),
            "a new mailbox accepts system messages"
        );
        if outer.is_none() {
            parent.send_system(SystemMessage::Supervise {
                child: cell.self_ref(),
                is_async: false,
            });
        }
        cell
    }

    /// `ActorCell.start()`: attach to the dispatcher, `register` and then `registerForExecution`. `Dispatcher.attach` lets the executor's
    /// rejection propagate to the caller (after `register_for_execution` has already published its `Error`); the registration stays.
    pub(crate) fn start(self: &Arc<Self>) -> Result<(), Rejected> {
        self.dispatcher.register(self);
        self.status.set_as_idle();
        self.register_for_execution(false, false).map(drop)
    }

    /// `context.parent`.
    pub(crate) fn parent_ref(&self) -> ActorRef {
        self.parent.clone()
    }

    /// `context.props`.
    pub(crate) fn props(&self) -> Props {
        self.props
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `clearFieldsForTermination`: what the factory captured is let go of. It is dropped outside the lock.
    fn release_props(&self) {
        let released = std::mem::replace(
            &mut *self.props.lock().unwrap_or_else(PoisonError::into_inner),
            Props::terminated(),
        );
        drop_guarded(released);
    }

    /// `props.dispatcher` of this actor when a deployment gave it one, for a child deployed on `..`.
    fn deployed_dispatcher_id(&self) -> Option<Arc<str>> {
        self.props
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dispatcher_id()
    }

    /// `context.dispatcher`.
    pub(crate) fn dispatcher(&self) -> Arc<Dispatcher> {
        self.dispatcher.clone()
    }

    /// The class of the user queue, what `QueueReportingActor` of `ActorMailboxSpec` reports.
    #[cfg(test)]
    pub(crate) fn user_queue_class_name(&self) -> &'static str {
        self.queue.class_name()
    }

    /// The state of the mailbox as the oracle prints it: `open|closed scheduled=<b> suspendCount=<n> queued=<n>`.
    #[cfg(test)]
    pub(crate) fn mailbox_view(&self) -> String {
        format!(
            "{} scheduled={} suspendCount={} queued={}",
            if self.status.is_closed() {
                "closed"
            } else {
                "open"
            },
            self.status.is_scheduled(),
            self.status.suspend_count(),
            self.queue.number_of_messages()
        )
    }

    /// Whether a system message is waiting (`hasSystemMessages`).
    #[cfg(test)]
    pub(crate) fn has_system_messages(&self) -> bool {
        self.system_queue.has_messages()
    }

    /// `self`: the reference the actor knows as its own (the repointable one for an actor made by `actorOf`).
    pub(crate) fn self_ref(&self) -> ActorRef {
        let outer = self.outer.lock().unwrap_or_else(PoisonError::into_inner);
        match &*outer {
            Some(outer) => outer.clone(),
            None => self.local_ref(),
        }
    }

    /// The reference to this cell itself, what a `RepointableActorRef` points to once it is installed.
    pub(crate) fn local_ref(&self) -> ActorRef {
        ActorRef(Arc::new(LocalActorRef(
            self.me.upgrade().expect("cell alive"),
        )))
    }

    // ---- dispatch ----

    /// `MessageDispatcher.registerForExecution` (`Dispatcher.scala:146-171`): schedules a turn when the state allows it.
    /// `set_as_scheduled` is the only door, so at most one turn runs at a time. If the executor rejects the mailbox it is
    /// submitted once more; a second rejection makes the mailbox idle again, publishes an `Error` and returns the rejection.
    /// `Ok(true)` means a turn was submitted.
    fn register_for_execution(
        self: &Arc<Self>,
        message_hint: bool,
        system_message_hint: bool,
    ) -> Result<bool, Rejected> {
        let can_run = self.status.can_be_scheduled_for_execution(
            message_hint,
            system_message_hint,
            || self.system_queue.has_messages(),
            || self.queue.has_messages(),
        );
        if !can_run || !self.status.set_as_scheduled() {
            return Ok(false);
        }
        if self.dispatcher.execute(self.clone()).is_ok() {
            return Ok(true);
        }
        match self.dispatcher.execute(self.clone()) {
            Ok(()) => Ok(true), // retry once
            Err(rejected) => {
                self.status.set_as_idle();
                report_dispatch_failure(
                    &self.system.events,
                    ErrorEvent {
                        cause: rejected_execution(),
                        log_source: DISPATCHER_CLASS.to_owned(),
                        log_class: DISPATCHER_CLASS.to_owned(),
                        message: Some("registerForExecution was rejected twice!".to_owned()),
                    },
                );
                Err(rejected)
            }
        }
    }

    /// `mbox.dispatcher eq this`, the identity guard of `MessageDispatcher.suspend/resume`. `mbox.actor eq actor` holds by construction: the
    /// status word belongs to this cell, and an actor that was stopped is `Closed`, which `suspend` and `resume` leave alone.
    fn runs_on(&self, dispatcher: &Dispatcher) -> bool {
        std::ptr::eq(&*self.dispatcher, dispatcher)
    }

    /// The cell takes `actor` as its instance (`_actor = newActor()`), remembering its class for reports.
    ///
    /// `class_name` is the user's code (Pekko's `getClass` is not), so it is asked before the state lock is taken, and what it
    /// throws costs only the label: the type `Props` were made with stands in. It never fails the creation.
    fn install_actor(&self, actor: Box<dyn Actor>) {
        // AssertUnwindSafe: only `&actor` crosses the boundary. The runtime holds no lock and has nothing half-written; the
        // call gets `&self`, so only the actor's own interior or shared state can be left as the panic found it.
        let class =
            catch_unwind(AssertUnwindSafe(|| actor.class_name())).unwrap_or_else(|thrown| {
                drop_guarded(thrown);
                self.props().actor_class()
            });
        let mut state = self.st.lock().unwrap();
        state.actor_class = Some(class);
        state.actor = Some(actor);
    }

    /// Runs the factory, with the behavior stack of the instance it makes (`newActor`). `replaced` is the instance a restart
    /// replaces; it is handed back unless the new one goes on running its `receive`. What the factory threw comes with it.
    fn new_instance(self: &Arc<Self>, replaced: Option<Box<dyn Actor>>) -> Made {
        let stale = (self.st.lock().unwrap().behaviors).start_construction(replaced.is_some());
        drop_each(stale);
        // AssertUnwindSafe: no lock of the cell is held and the cell has no instance; the half-built one is gone with the
        // unwind. What the factory did through its context was done by complete calls, so it stays the actor's, as in Pekko.
        // State the factory captures is the user's, as in the JVM.
        match catch_unwind(AssertUnwindSafe(|| self.props().new_actor(self))) {
            Ok(actor) => {
                let replaced = (self.st.lock().unwrap().behaviors).finish_construction(replaced);
                Ok((actor, replaced))
            }
            Err(payload) => {
                self.clear_behaviors();
                Err((payload, replaced))
            }
        }
    }

    /// `context.become(behavior, discardOld)`.
    pub(crate) fn push_behavior(&self, behavior: Behavior, discard_old: bool) {
        let replaced = (self.st.lock().unwrap().behaviors).push(behavior, discard_old);
        drop_guarded(replaced);
    }

    /// `context.unbecome()`.
    pub(crate) fn pop_behavior(&self) {
        let removed = self.st.lock().unwrap().behaviors.pop();
        match removed {
            Ok(removed) => drop_each(removed),
            Err(NoActorYet) => throw(Throwable::new(
                "java.lang.NullPointerException",
                Some(NO_RECEIVE_YET),
            )),
        }
    }

    /// `behaviorStack = emptyBehaviorStack`. The captures are dropped outside the state lock.
    fn clear_behaviors(&self) {
        let cleared = self.st.lock().unwrap().behaviors.clear();
        drop_each(cleared);
    }

    /// The cell has no instance any more (`clearActorFields`).
    fn remove_actor(&self) {
        self.clear_behaviors();
        self.set_current(None);
        let actor = {
            let mut state = self.st.lock().unwrap();
            state.actor_class = None;
            state.actor.take()
        };
        drop_guarded(actor);
    }

    /// `currentMessage = ...`. The user's value it replaces is dropped outside the state lock, and a panic of its `Drop` stops here.
    fn set_current(&self, current: Option<Envelope>) {
        let replaced = std::mem::replace(&mut self.st.lock().unwrap().current, current);
        drop_guarded(replaced);
    }

    /// The reads of the internal mailbox view (`Q-RT-4`). The queue, which may be the user's, is asked with no lock held.
    #[cfg_attr(not(test), allow(dead_code))]
    fn view_mailbox(&self) -> MailboxView {
        let current_message = self
            .st
            .lock()
            .unwrap()
            .current
            .as_ref()
            .map(|envelope| envelope.message.clone());
        MailboxView {
            has_messages: self.queue.has_messages(),
            number_of_messages: self.queue.number_of_messages(),
            cell: Some(ActorCellView {
                is_scheduled: self.status.is_scheduled(),
                is_suspended: self.status.is_suspended(),
                current_message,
            }),
        }
    }

    /// `clazz(actor)`. A call of its own, so the state lock is released before the event that carries it is published.
    fn log_class(&self) -> String {
        reporter_class(self.st.lock().unwrap().actor_class)
    }

    /// `ActorCell.handleException` for a failed dispatch (`Dispatch.scala:136-148`): the sender swallows the exception and reports
    /// it, naming an interrupted send apart. The report of a `NoStackTrace` repeats its message.
    fn swallow_failed_send(&self, cause: Throwable) {
        let message = if cause.is_interruption() {
            "interrupted during message send".to_owned()
        } else if cause.is_a(NO_STACK_TRACE) {
            let said = cause.message().unwrap_or("null");
            format!("swallowing exception during message send: {said}")
        } else {
            "swallowing exception during message send".to_owned()
        };
        report_dispatch_failure(
            &self.system.events,
            ErrorEvent {
                cause,
                log_source: self.path.to_string(),
                log_class: self.log_class(),
                message: Some(message),
            },
        );
    }

    pub(crate) fn system_dispatch(self: &Arc<Self>, msg: SystemMessage) {
        if let Err(msg) = self.system_queue.enqueue(msg) {
            self.dead_system_message(msg); // the queue is closed: the actor terminated
            return;
        }
        // Pekko's `try dispatcher.systemDispatch(..) catch handleException` covers the whole send; here only the registration is
        // guarded, not the enqueue and the dead-letter hand-over above. AssertUnwindSafe: no lock of the cell is held while the
        // executor runs; what it throws leaves the mailbox as scheduled, as `registerForExecution` does (only a rejection is undone)
        match catch_unwind(AssertUnwindSafe(|| {
            self.register_for_execution(false, true)
        })) {
            Ok(Ok(_)) => {}
            Ok(Err(_)) => self.swallow_failed_send(rejected_execution()),
            Err(payload) => self.swallow_failed_send(throwable_of(payload)),
        }
    }

    fn enqueue_user(self: &Arc<Self>, env: Envelope) {
        let receiver = self.self_ref();
        // `sendMessage`: what the user's queue throws stops here, it never reaches the caller of `tell`
        let enqueued = match catch_unwind(AssertUnwindSafe(|| {
            enqueue_unless_closed(&self.status, &*self.queue, &receiver, env)
        })) {
            Ok(enqueued) => enqueued,
            Err(payload) => return self.swallow_failed_send(throwable_of(payload)),
        };
        // a message the queue refused is already dead-lettered: it needs no turn
        if enqueued.awaits_consumption && self.register_for_execution(true, false).is_err() {
            self.swallow_failed_send(rejected_execution());
        }
        for env in enqueued.dead {
            self.system.dead_letter_mailbox.enqueue(&receiver, env);
        }
    }

    /// System messages that reach a terminated actor go to the `deadLetterMailbox` (`systemEnqueue(self, handle)`).
    fn dead_system_message(&self, msg: SystemMessage) {
        self.system
            .dead_letter_mailbox
            .system_enqueue(&self.self_ref(), msg);
    }

    /// `Mailbox.run`: all system messages, then user messages up to the throughput limit, system messages being drained again
    /// after each user message; then idle again and re-register if work is left.
    pub(crate) fn run_mailbox(cell: &Arc<ActorCell>) {
        // `try ... finally`: actor code is caught where it runs, so what still unwinds here comes from the user's queue
        let turn = catch_unwind(AssertUnwindSafe(|| {
            if !cell.status.is_closed() {
                cell.process_all_system_messages();
                cell.process_mailbox();
            }
        }));
        cell.status.set_as_idle();
        // `hasMessages` is the user's too. In Pekko a rejection here escapes into the pool; it has already been reported
        let rescheduled = catch_unwind(AssertUnwindSafe(|| {
            let _ = cell.register_for_execution(false, false);
        }));
        // as in `finally`, what it throws replaces what the turn threw
        if let Err(payload) = rescheduled.and(turn) {
            cell.report_uncaught(throwable_of(payload));
        }
    }

    /// The `uncaughtExceptionHandler` of the system's threads: the thread goes on and the failure is logged. A plain publication
    /// (`ActorSystem.scala:875-880`), without the recursion guard, so what delivering it reports reaches the other subscribers.
    fn report_uncaught(&self, cause: Throwable) {
        const SYSTEM_CLASS: &str = "org.apache.pekko.actor.ActorSystemImpl";
        let thread = std::thread::current();
        let report = ErrorEvent {
            cause,
            log_source: format!("{SYSTEM_CLASS}({})", self.path.address().system()),
            log_class: SYSTEM_CLASS.to_owned(),
            message: Some(format!(
                "Uncaught error from thread [{}]",
                thread.name().unwrap_or_default()
            )),
        };
        self.publish_unguarded(|events| events.publish_error(report));
    }

    /// `Mailbox.processAllSystemMessages`: a message found after the mailbox closed is handled as a dead one.
    fn process_all_system_messages(self: &Arc<Self>) {
        loop {
            let batch = self.system_queue.drain();
            if batch.is_empty() {
                break;
            }
            let mut todo = VecDeque::from(batch);
            while let Some(m) = todo.pop_front() {
                let before = self.delivery_state();
                if self.status.is_closed() {
                    self.dead_system_message(m);
                } else if m.is_deferred_in(before) {
                    self.st.lock().unwrap().deferred.push(m);
                } else {
                    // `systemInvoke`'s `catch` (`ActorCell.scala:542-544`): what a system message throws is a failure of this
                    // actor, and the rest of the batch is still processed
                    // AssertUnwindSafe: as in `fail`; the cell holds no lock across what can throw
                    if let Err(thrown) = catch_unwind(AssertUnwindSafe(|| self.system_invoke(m))) {
                        self.handle_invoke_failure(throwable_of(thrown));
                    }
                }
                // the state went down: what was deferred goes before the rest of the batch
                if self.delivery_state() < before {
                    let deferred = std::mem::take(&mut self.st.lock().unwrap().deferred);
                    for earlier in deferred.into_iter().rev() {
                        todo.push_front(earlier);
                    }
                }
            }
        }
    }

    /// `calculateState`
    fn delivery_state(&self) -> DeliveryState {
        if self.waits_for_children() {
            DeliveryState::WaitingForChildren
        } else if self.status.is_suspended() {
            DeliveryState::Suspended
        } else {
            DeliveryState::Default
        }
    }

    /// `waitingForChildrenOrNull ne null`: the children that are dying hold back a `Recreation` or a `Creation`.
    fn waits_for_children(&self) -> bool {
        matches!(
            *self.children.lock().unwrap(),
            Children::Terminating {
                reason: SuspendReason::Recreation | SuspendReason::Creation,
                ..
            }
        )
    }

    /// `Mailbox.processMailbox`: up to `throughput` user messages while the mailbox is neither suspended nor closed.
    fn process_mailbox(self: &Arc<Self>) {
        let clock = self.dispatcher.clock();
        let mut turn = self.dispatcher.turn_policy().begin(clock);
        while self.status.should_process_message() {
            let Some(env) = self.queue.dequeue() else {
                break;
            };
            self.invoke(env);
            self.process_all_system_messages();
            if !turn.allows_another(clock) {
                break;
            }
        }
    }

    /// Runs `f` on the actor instance (taken out of the cell while the callback runs).
    fn with_actor(
        self: &Arc<Self>,
        f: impl FnOnce(&mut (dyn Actor + 'static), &mut ActorContext),
    ) -> Result<(), Throwable> {
        let Some(mut actor) = self.st.lock().unwrap().actor.take() else {
            return Ok(());
        };
        // AssertUnwindSafe: the instance is outside the cell and no lock of the cell is held; it is put back whatever happened,
        // for supervision to decide about it: one whose `pre_start` failed is dropped (`create`), and one whose `post_restart`
        // failed is not resumed (`FailedFatally` turns a `Resume` into a restart).
        // What `ctx` did before the throw (children, watches) is the actor's and stays, as in Pekko.
        let result = catch_unwind(AssertUnwindSafe(|| {
            let mut ctx = ActorContext { cell: self };
            f(actor.as_mut(), &mut ctx);
        }));
        self.st.lock().unwrap().actor = Some(actor);
        result.map_err(throwable_of)
    }

    /// `handleInvokeFailure`: suspend the mailbox and every child, mark the actor failed and report to the parent, which decides.
    /// A `Failed` that is still the current message, handled already or not, gives the perpetrator (`FaultHandling.scala:220-224`).
    fn handle_invoke_failure(self: &Arc<Self>, cause: Throwable) {
        self.fail(cause, self.current_failed_child(), &[]);
    }

    /// `handleInvokeFailure(childrenNotToSuspend, t)`: it has no `isFailed` guard, so every failure suspends and reports. `failed_child`
    /// sent the `Failed` being processed: unless this actor was already failed it becomes the perpetrator and, having suspended itself, is
    /// not suspended again. `still_suspended` are the survivors of a restart that failed: not resumed since the failure that caused it.
    /// What the handling itself throws is the emergency stop.
    fn fail(
        self: &Arc<Self>,
        cause: Throwable,
        failed_child: Option<ActorRef>,
        still_suspended: &[ActorRef],
    ) {
        // AssertUnwindSafe: no lock of the cell is held across a send, and the cell that was left halfway is stopped for good
        let handled = catch_unwind(AssertUnwindSafe(|| {
            self.suspend_and_report(cause.clone(), failed_child, still_suspended);
        }));
        if let Err(payload) = handled {
            self.emergency_stop(&cause, throwable_of(payload));
        }
    }

    /// The `try` of `handleInvokeFailure`.
    fn suspend_and_report(
        self: &Arc<Self>,
        cause: Throwable,
        failed_child: Option<ActorRef>,
        still_suspended: &[ActorRef],
    ) {
        let skipped = {
            let mut st = self.st.lock().unwrap();
            if st.failed.is_failed() {
                None
            } else {
                st.failed.set_failed(failed_child.clone());
                failed_child
            }
        };
        self.dispatcher.suspend(self); // suspendNonRecursive
        // a snapshot: a send to a dead child runs user code (the queues of the `DeadLetter` subscribers)
        let children = self.children.lock().unwrap().children();
        for k in children
            .iter()
            .filter(|k| Some(*k) != skipped.as_ref() && !still_suspended.contains(k))
        {
            k.send_system(SystemMessage::Suspend); // suspendChildren
        }
        self.parent.send_system(SystemMessage::Failed {
            child: self.self_ref(),
            cause: Throwable::reported_to_supervisor(cause),
        });
    }

    /// The `catch` of `handleInvokeFailure` (`FaultHandling.scala:235-244`): `failure` could not be handled because of
    /// `thrown`, so the supervisor is not asked; the children are stopped and the actor terminates without waiting for them.
    fn emergency_stop(self: &Arc<Self>, failure: &Throwable, thrown: Throwable) {
        let message = format!(
            "emergency stop: exception in failure handling for class {}{}",
            failure.class,
            no_stack_trace_text(failure)
        );
        self.publish_caused_error(thrown, Some(message));
        // `try children.foreach(stop) finally finishTerminate()`
        // AssertUnwindSafe: `stop_actor` holds no lock across a send
        let stopped = catch_unwind(AssertUnwindSafe(|| {
            let children = self.children.lock().unwrap().children();
            for child in &children {
                self.stop_actor(child);
            }
        }));
        // no `setTerminated()` here: `postStop` still sees the children and may create one more
        let finished = catch_unwind(AssertUnwindSafe(|| self.finish_terminate()));
        // only now: each child holds its parent, so what a dead cell still holds of a child would keep both from ever being
        // freed (Pekko relies on the GC): the children, their restart statistics and the perpetrator of an escalation. They
        // are dropped outside the locks, because the last reference to a cell takes the user's values with it
        let children = std::mem::replace(&mut *self.children.lock().unwrap(), Children::Terminated);
        let (restarts, perpetrator) = {
            let mut st = self.st.lock().unwrap();
            let perpetrator = st.failed.perpetrator();
            st.failed.set_failed(None); // `perpetrator` above still holds it
            (std::mem::take(&mut st.restart_stats), perpetrator)
        };
        // each reference under a guard of its own: a second panicking `Drop` while the first one unwinds aborts the process
        let kept = children.children(); // so that dropping the container frees no cell
        drop(children);
        kept.into_iter().for_each(drop_guarded);
        restarts.into_iter().for_each(|(child, stats)| {
            drop_guarded(child);
            drop_guarded(stats);
        });
        drop_guarded(perpetrator);
        if let Err(payload) = finished.and(stopped) {
            resume_unwind(payload);
        }
    }

    pub(crate) fn current_sender(&self) -> Option<ActorRef> {
        let state = self.st.lock().unwrap();
        state
            .current
            .as_ref()
            .and_then(|current| current.sender.clone())
    }

    /// `invoke`: the message is the current one while it is processed, and stays so if processing it fails.
    fn invoke(self: &Arc<Self>, env: Envelope) {
        let influences = influences_receive_timeout(&env.message);
        self.receive_timer.message_starts(influences);
        self.set_current(Some(Envelope {
            message: env.message.clone(),
            sender: env.sender.clone(),
        }));
        match self.process_message(env) {
            Ok(()) => self.set_current(None),
            Err(cause) => self.handle_invoke_failure(cause),
        }
        // failed or not. What the scheduler refuses here leaves the turn, as the queue's failures do: `run_mailbox` ends it,
        // registers the mailbox again and reports it as uncaught
        if let Err(refused) = self.check_receive_timeout(influences) {
            throw(refused);
        }
    }

    fn process_message(self: &Arc<Self>, env: Envelope) -> Result<(), Throwable> {
        // auto-received messages are handled by the cell itself
        if env.message.is::<PoisonPill>() {
            self.self_ref().stop();
            return Ok(());
        }
        // `Kill` is auto-received: it makes the actor throw `ActorKilledException`
        if env.message.is::<Kill>() {
            let class = "org.apache.pekko.actor.ActorKilledException";
            return Err(Throwable::new(class, Some("Kill")));
        }
        // `Identify` is auto-received: the cell answers, with no sender, and `receive` never sees it
        if let Some(identify) = env.message.downcast_ref::<Identify>() {
            let identity = ActorIdentity {
                correlation_id: identify.message_id.clone(),
                actor_ref: Some(self.self_ref()),
            };
            let asker = env
                .sender
                .unwrap_or_else(|| self.system.dead_letters.clone());
            asker.tell_any(Arc::new(identity), None);
            return Ok(());
        }
        let mut msg = env.message;
        // `receivedTerminated`: only a Terminated that is still queued for us is delivered (unwatch cancels it). The message of a
        // `watch_with` takes its place as the current message; it is not auto-received, whatever its type.
        if let Some(t) = msg.downcast_ref::<Terminated>() {
            let queued = self.st.lock().unwrap().terminated_queued.remove(&t.actor);
            let Some(custom) = queued else {
                return Ok(());
            };
            if let Some(custom) = custom {
                msg = custom.message.clone();
                self.set_current(Some(Envelope {
                    message: msg.clone(),
                    sender: env.sender.clone(),
                }));
            }
        }
        // `receiveMessage`: `aroundReceive` with the top of the behavior stack, kept alive here while it runs. An instance that
        // is still there with its stack cleared (a restart that did not finish clearing it) has no `behaviorStack.head`.
        let (receive, no_behavior) = {
            let st = self.st.lock().unwrap();
            let cleared = st.actor.is_some() && st.behaviors.is_empty();
            (CurrentReceive(st.behaviors.current()), cleared)
        };
        if no_behavior {
            let class = "java.util.NoSuchElementException";
            return Err(Throwable::new(class, Some("head of empty list"))
                .with_superclasses(["java.lang.RuntimeException"]));
        }
        let ran = self.with_actor(|a, ctx| a.around_receive(ctx, &receive, &msg));
        drop_guarded(receive);
        ran
    }

    // ---- system messages ----

    fn system_invoke(self: &Arc<Self>, msg: SystemMessage) {
        match msg {
            SystemMessage::Create(failure) => self.create(failure),
            SystemMessage::Terminate => self.terminate(),
            SystemMessage::Failed { child, cause } => self.handle_failure(child, cause),
            SystemMessage::Recreate { cause } => self.fault_recreate(cause),
            SystemMessage::Resume { cause } => self.fault_resume(cause),
            SystemMessage::Suspend => self.fault_suspend(),
            SystemMessage::Supervise { child, is_async } => self.supervise(child, is_async),
            SystemMessage::Watch { watchee, watcher } => self.add_watcher(watchee, watcher),
            SystemMessage::Unwatch { watchee, watcher } => self.rem_watcher(watchee, watcher),
            SystemMessage::DeathWatchNotification {
                actor,
                existence_confirmed,
                address_terminated,
            } => self.watched_actor_terminated(actor, existence_confirmed, address_terminated),
        }
    }

    /// `create(failure)`: a cell that could not be made fails with the exception it was given (`failure.foreach { throw _ }`).
    fn create(self: &Arc<Self>, failure: Option<Throwable>) {
        if let Some(failure) = failure {
            self.handle_invoke_failure(failure);
            return;
        }
        // `newActor()` runs the user's factory: a throw there is an `ActorInitializationException`, like one in `preStart`
        let actor = match self.new_instance(None) {
            Ok((actor, _)) => actor,
            Err((payload, _)) => {
                let cause = self.creation_failure(throwable_of(payload));
                self.handle_invoke_failure(cause);
                return;
            }
        };
        self.install_actor(actor);
        // what `pre_start` set is scheduled in the same step: what the scheduler refuses fails the creation too
        let started = self
            .with_actor(|a, ctx| a.around_pre_start(ctx))
            .and_then(|()| self.check_receive_timeout(true));
        if let Err(thrown) = started {
            // the half-built actor is dropped (so `postStop` never runs) and the supervisor decides (default: stop)
            self.remove_actor();
            let cause = self.creation_failure(thrown);
            self.handle_invoke_failure(cause);
        }
    }

    /// `ActorInitializationException(self, "exception during creation, root cause message: [..]", cause)` (`ActorCell.create`).
    /// An interrupted creation is `setFailedFatally` instead: the failure keeps no perpetrator, so `fault_create` refuses
    /// to make the actor again.
    fn creation_failure(&self, thrown: Throwable) -> Throwable {
        if thrown.is_interruption() {
            self.st.lock().unwrap().failed = FailedInfo::FailedFatally;
            let text = format!("{}: interruption during creation", self.path);
            return Throwable::new(
                "org.apache.pekko.actor.ActorInitializationException",
                Some(&text),
            )
            .with_cause(thrown)
            .of_actor(self.self_ref());
        }
        let mut root_cause = &thrown; // `rootCauseOf`
        while let Some(cause) = &root_cause.cause {
            root_cause = cause;
        }
        let root_message = root_cause
            .message
            .as_deref()
            .unwrap_or("No message available");
        Throwable::new(
            "org.apache.pekko.actor.ActorInitializationException",
            Some(&format!(
                "{}: exception during creation, root cause message: [{root_message}]",
                self.path
            )),
        )
        .with_cause(thrown)
        .of_actor(self.self_ref())
    }

    /// `PreRestartException(self, e, originalCause, optionalMessage)`: its message names the class of the failure that caused the
    /// restart and that of the message being processed then. Its cause is `e`, what `preRestart` threw.
    fn pre_restart_failure(
        &self,
        thrown: Throwable,
        cause: &Throwable,
        message: Option<&AnyMessage>,
    ) -> Throwable {
        let message = message.map_or_else(
            || "None".to_owned(),
            |message| format!("class {}", message_class(message)),
        );
        let (path, class) = (&self.path, &cause.class);
        let text = format!("{path}: exception in preRestart(class {class}, {message})");
        Throwable::new("org.apache.pekko.actor.PreRestartException", Some(&text))
            .with_cause(thrown)
            .of_restart(self.self_ref(), cause.clone())
    }

    /// `PostRestartException(self, e, originalCause)`: its message names the class of the failure that caused the restart, its
    /// cause is `e`, what the factory or `postRestart` threw.
    fn post_restart_failure(&self, thrown: Throwable, original_cause: &Throwable) -> Throwable {
        Throwable::new(
            "org.apache.pekko.actor.PostRestartException",
            Some(&format!(
                "{}: exception post restart (class {})",
                self.path, original_cause.class
            )),
        )
        .with_cause(thrown)
        .of_restart(self.self_ref(), original_cause.clone())
    }

    /// `actor.supervisorStrategy` (once per handled `Failed` and once per child terminated): asked of the instance of the cell, the
    /// one being replaced while it restarts. `None` without an instance; `Err` is what the user's code panicked with.
    fn current_strategy(self: &Arc<Self>) -> Option<Result<SupervisorStrategy, Throwable>> {
        let (actor, restarting) = {
            let mut st = self.st.lock().unwrap();
            match st.actor.take() {
                Some(actor) => (Some(actor), false),
                None => (st.replaced_actor.take(), true),
            }
        };
        let actor = actor?;
        let strategy = catch_unwind(AssertUnwindSafe(|| actor.supervisor_strategy()));
        let mut st = self.st.lock().unwrap();
        if restarting {
            st.replaced_actor = Some(actor);
        } else {
            st.actor = Some(actor);
        }
        drop(st); // before the panic's payload is dropped
        Some(strategy.map_err(throwable_of))
    }

    /// The sender of a `Failed` that is still the current message, which `handleInvokeFailure` takes as the perpetrator
    /// (`FaultHandling.scala:221`): the failed child for the system message; for one a user told, whoever sent it, whatever
    /// child it names. `None` stands for `self`, and serves no sender too: neither is a child.
    fn current_failed_child(&self) -> Option<ActorRef> {
        let sender = {
            let st = self.st.lock().unwrap();
            let current = st.current.as_ref()?;
            current.message.downcast_ref::<Failed>()?;
            current.sender.clone()
        };
        sender.filter(|sender| *sender != self.self_ref())
    }

    /// `handleFailure`: hand the failure of a child to the strategy, and escalate what it does not handle.
    fn handle_failure(self: &Arc<Self>, child: ActorRef, cause: Throwable) {
        let failed = Failed {
            child: child.clone(),
            cause: cause.clone(),
        };
        // set before the child is looked up, and not cleared afterwards
        self.set_current(Some(Envelope {
            message: Arc::new(failed),
            sender: Some(child.clone()),
        }));
        if self.children.lock().unwrap().get_by_ref(&child).is_none() {
            return; // not (or no longer) our child: the failure is dropped
        }
        let stats = self.restart_stats_of(&child);
        let children = self.supervised_children();
        // a strategy that throws is handled like `Escalate` (Pekko: the exception leaves `handleFailure`): this actor fails
        // with it, and the child that failed, which has suspended itself already, is not suspended again
        let handled = self
            .current_strategy()
            .unwrap_or_else(|| Ok(SupervisorStrategy::default()))
            .and_then(|strategy| {
                let handled = self.run_hook(|context| {
                    let hooks = strategy.hooks();
                    hooks.handle_failure(context, &child, &cause, &stats, &children)
                });
                drop_guarded(strategy); // it holds the captures of the user
                handled
            });
        match handled {
            Ok(true) => {}
            Ok(false) => self.escalate(child, cause),
            Err(thrown) => self.fail(thrown, Some(child), &[]),
        }
    }

    /// Runs a hook of a strategy with the context of this actor. `Err` is what it threw.
    fn run_hook<T>(
        self: &Arc<Self>,
        hook: impl FnOnce(&mut ActorContext) -> T,
    ) -> Result<T, Throwable> {
        // AssertUnwindSafe: no lock of the cell is held, and what the hook did through the context stays done, as in Pekko
        catch_unwind(AssertUnwindSafe(|| hook(&mut ActorContext { cell: self })))
            .map_err(throwable_of)
    }

    fn supervised_children(self: &Arc<Self>) -> SupervisedChildren {
        SupervisedChildren { cell: self.clone() }
    }

    /// The restart statistics of a child of this actor.
    pub(crate) fn restart_stats_of(&self, child: &ActorRef) -> ChildRestartStats {
        self.st
            .lock()
            .unwrap()
            .restart_stats
            .entry(child.clone())
            .or_insert_with(|| ChildRestartStats::new(child.clone()))
            .clone()
    }

    /// What `logFailure` publishes: a `Warning` for `Resume` and an `Error` for `Restart` and `Stop`, both with the failed child
    /// as source and the strategy as class.
    pub(crate) fn log_failure(
        &self,
        strategy_class: &str,
        child: &ActorRef,
        cause: &Throwable,
        decision: Directive,
    ) {
        let log_source = child.path().to_string();
        let log_class = strategy_class.to_owned();
        let message = logged_message(cause);
        self.publish_unguarded(|events| {
            if decision == Directive::Resume {
                events.publish_warning(WarningEvent {
                    log_source,
                    log_class,
                    message,
                });
            } else {
                events.publish_error(ErrorEvent {
                    cause: cause.clone(),
                    log_source,
                    log_class,
                    message,
                });
            }
        });
    }

    /// The publications of supervision and lifecycle: `ActorCell.publish` (`ActorCell.scala:747-750`, swallows NonFatal) and the
    /// plain `eventStream.publish` of `FaultHandling`. Without the recursion guard of `report_dispatch_failure`, so the reports of a
    /// subscriber that cannot be scheduled still reach the subscribers. What a subscriber panics with stops here.
    fn publish_unguarded(&self, publish: impl FnOnce(&EventStream)) {
        let _ =
            catch_unwind(AssertUnwindSafe(|| publish(&self.system.events))).map_err(drop_guarded);
    }

    /// `Escalate` (`handleFailure` returns false, so the supervisor rethrows the child's exception and `handleInvokeFailure` runs for it):
    /// this actor fails with the very same cause; the failed child is not suspended again.
    fn escalate(self: &Arc<Self>, child: ActorRef, cause: Throwable) {
        self.fail(cause, Some(child), &[]);
    }

    /// `faultSuspend`: suspend this actor and, recursively, its children (the failed parent's whole subtree waits for the decision).
    fn fault_suspend(self: &Arc<Self>) {
        self.dispatcher.suspend(self); // suspendNonRecursive
        // a snapshot, as in `suspend_and_report`: a send to a dead child runs user code, which may read the children
        let children = self.children.lock().unwrap().children();
        for k in children {
            k.send_system(SystemMessage::Suspend);
        }
    }

    /// `faultResume`: the same instance carries on, and the failed message stays the current one. `resumeChildren`: the child whose failure was escalated gets
    /// the cause back (it clears its own failure), every other child only loses one suspension. `cause` is `None` for an actor that was merely suspended
    /// along with its failed parent.
    fn fault_resume(self: &Arc<Self>, cause: Option<Throwable>) {
        if self.has_no_instance() {
            // there is no instance to resume (it never got created): `Resume` becomes `Create`
            self.change_into_create("Resume", cause.as_ref());
            return;
        }
        let failed_fatally = matches!(self.st.lock().unwrap().failed, FailedInfo::FailedFatally);
        if let Some(cause) = cause.clone().filter(|_| failed_fatally) {
            self.publish_error(format!("changing Resume into Restart after {cause}"));
            self.fault_recreate(cause);
            return;
        }
        let perp = self.st.lock().unwrap().failed.perpetrator();
        self.resume_after_failure(cause.is_some());
        let children = self.children.lock().unwrap().children(); // a snapshot, as in `fault_suspend`
        for k in children {
            let own = if Some(&k) == perp.as_ref() {
                cause.clone()
            } else {
                None
            };
            k.send_system(SystemMessage::Resume { cause: own });
        }
    }

    /// `faultRecreate`: `preRestart` on the failed instance, wait for the children to die, then `finishRecreate`.
    fn fault_recreate(self: &Arc<Self>, cause: Throwable) {
        if self.has_no_instance() {
            // there is no instance to restart (it never got created): `Recreate` becomes `Create`
            self.change_into_create("Recreate", Some(&cause));
            return;
        }
        if self.children.lock().unwrap().is_terminating() {
            // the actor is shutting down anyway: `faultResume(null)` keeps the suspend counters balanced and the failure
            self.fault_resume(None);
            return;
        }
        self.publish_lifecycle("restarting");
        let (message, failed_fatally) = {
            let st = self.st.lock().unwrap();
            let fatally = matches!(st.failed, FailedInfo::FailedFatally);
            let message = st.current.as_ref().map(|current| current.message.clone());
            (message, fatally)
        };
        if !failed_fatally
            && let Err(thrown) =
                self.with_actor(|a, ctx| a.around_pre_restart(ctx, &cause, message.as_ref()))
        {
            let text = thrown.message.clone();
            let failure = self.pre_restart_failure(thrown, &cause, message.as_ref());
            self.publish_caused_error(failure, text);
        }
        drop(message); // so that the cell's own drop, which is guarded, is the last one
        self.set_current(None); // `clearActorFields`
        self.clear_behaviors();
        // `assert(mailbox.isSuspended, ..)` (`dungeon/FaultHandling.scala:120`): a `restartChild` that did not suspend first.
        // Going on would park the instance with the mailbox open, and what the actor is told would be lost.
        if !self.status.is_suspended() {
            let status = self.status.current_status();
            let text = format!(
                "assertion failed: mailbox must be suspended during restart, status={status}"
            );
            let refused = Throwable::new("java.lang.AssertionError", Some(&text))
                .with_superclasses(["java.lang.Error"]);
            self.handle_invoke_failure(refused);
            return;
        }
        {
            let mut st = self.st.lock().unwrap();
            st.replaced_actor = st.actor.take();
        }
        if self.children.lock().unwrap().set_recreation_reason() {
            self.st.lock().unwrap().recreate_cause = Some(cause);
        } else {
            self.finish_recreate(cause);
        }
    }

    /// `actor eq null`: the cell has no instance, and none waits to be replaced (an actor that restarts while its children die
    /// keeps `_actor` in Pekko, here it is parked in `replaced_actor`).
    fn has_no_instance(&self) -> bool {
        let state = self.st.lock().unwrap();
        state.actor.is_none() && state.replaced_actor.is_none()
    }

    /// `changing <directive> into Create after <cause>`: publishes the error, then `faultCreate`.
    fn change_into_create(self: &Arc<Self>, directive: &str, cause: Option<&Throwable>) {
        let cause = cause.map_or_else(|| "null".to_owned(), ToString::to_string);
        self.publish_error(format!("changing {directive} into Create after {cause}"));
        self.fault_create();
    }

    /// `if (system.settings.DebugLifecycle) publish(Debug(self.path.toString, clazz(actor), message))`.
    fn publish_lifecycle(&self, message: &str) {
        let instance_class = self.st.lock().unwrap().actor_class;
        self.publish_lifecycle_of(instance_class, message);
    }

    /// [`publish_lifecycle`](Self::publish_lifecycle) for an instance of `instance_class`, which may be gone from the cell.
    fn publish_lifecycle_of(&self, instance_class: Option<&'static str>, message: &str) {
        if self.system.settings.debug_lifecycle {
            let debug = DebugEvent {
                log_source: self.path.to_string(),
                log_class: reporter_class(instance_class),
                message: message.to_owned(),
            };
            self.publish_unguarded(|events| events.publish_debug(debug));
        }
    }

    /// `eventStream.publish(Error(self.path.toString, clazz(actor), message))`: an `Error` with no cause.
    pub(crate) fn publish_error(&self, message: String) {
        let no_cause = Throwable::new("org.apache.pekko.event.Logging$Error$NoCause$", None);
        self.publish_caused_error(no_cause, Some(message));
    }

    /// `eventStream.publish(Error(cause, self.path.toString, clazz(actor), message))`.
    fn publish_caused_error(&self, cause: Throwable, message: Option<String>) {
        let error = ErrorEvent {
            cause,
            log_source: self.path.to_string(),
            log_class: self.log_class(),
            message,
        };
        self.publish_unguarded(|events| events.publish_error(error));
    }

    /// `faultCreate`: stop the children, then create the actor again (`finishCreate`) once they are gone.
    fn fault_create(self: &Arc<Self>) {
        // `assert(perpetrator == self)`: an actor is created again only because of a failure of its own. What `assert` throws
        // is a failure of this actor (`systemInvoke` hands it to `handleInvokeFailure`).
        let own_failure = matches!(self.st.lock().unwrap().failed, FailedInfo::FailedRef(None));
        if !own_failure {
            let refused = Throwable::new("java.lang.AssertionError", Some("assertion failed"))
                .with_superclasses(["java.lang.Error"]);
            self.handle_invoke_failure(refused);
            return;
        }
        self.receive_timer.turn_off();
        let children = self.children.lock().unwrap().children();
        for child in &children {
            self.stop_actor(child);
        }
        if !self.children.lock().unwrap().set_creation_reason() {
            self.finish_create();
        }
    }

    /// `finishCreate`: resume the mailbox, forget the failure and run `Create` again.
    fn finish_create(self: &Arc<Self>) {
        self.resume_after_failure(true);
        self.create(None);
    }

    /// `resumeNonRecursive` + `clearFailed` (a child that was only suspended along with its parent keeps its own failure state).
    fn resume_after_failure(self: &Arc<Self>, clear_failed: bool) {
        // `try resumeNonRecursive() finally clearFailed()`: registering the mailbox asks the queue's `has_messages`, the user's code.
        // AssertUnwindSafe: what is left to do only clears the failure, and what was thrown is raised again unchanged
        let resumed = catch_unwind(AssertUnwindSafe(|| self.dispatcher.resume(self)));
        if clear_failed {
            // a poisoned lock must not replace what was thrown
            let mut st = self.st.lock().unwrap_or_else(PoisonError::into_inner);
            st.failed.clear_failed();
        }
        if let Err(thrown) = resumed {
            resume_unwind(thrown);
        }
    }

    /// `finishRecreate`: resume the mailbox, create the fresh instance, run its `postRestart` and only then restart the children that
    /// `preRestart` did not stop.
    fn finish_recreate(self: &Arc<Self>, cause: Throwable) {
        // taken before the new instance exists: the children it creates are not restarted
        let survivors = self.children.lock().unwrap().children();
        self.resume_after_failure(true);
        let replaced = self.st.lock().unwrap().replaced_actor.take();
        let (fresh, replaced) = match self.new_instance(replaced) {
            Ok(made) => made,
            Err((payload, replaced)) => {
                // the old instance stays in place, so it is stopped (and post-stopped) with the cell; it never receives
                // again (`FailedFatally`)
                self.st.lock().unwrap().actor = replaced;
                self.fail_restart(throwable_of(payload), &cause, &survivors);
                return;
            }
        };
        self.install_actor(fresh);
        drop_guarded(replaced);
        let restarted = self
            .with_actor(|a, ctx| a.around_post_restart(ctx, &cause))
            .and_then(|()| self.check_receive_timeout(true));
        if let Err(thrown) = restarted {
            // the new instance stays in place (Pekko keeps `_actor`): it gets its `postStop` when the actor stops
            self.fail_restart(thrown, &cause, &survivors);
            return;
        }
        self.publish_lifecycle("restarted"); // before any survivor hears of the restart
        for survivor in survivors {
            self.restart_survivor(&survivor, cause.clone());
        }
    }

    /// `child.restart(cause)` in a `try` of its own (`FaultHandling.scala:293-297`): what the send throws is published as
    /// `restarting <child>`, the restart of this actor stays done and the caller goes on with the other survivors.
    /// `classic_fault_propagation` reaches that branch through the dead-letter hand-over; no test reaches it through
    /// the executor (AC-CELL-007.4, `MBX-RS-02` pending).
    fn restart_survivor(&self, survivor: &ActorRef, cause: Throwable) {
        // AssertUnwindSafe: no lock of the cell is held, and what the send had queued stays queued
        let sent = catch_unwind(AssertUnwindSafe(|| {
            survivor.send_system(SystemMessage::Recreate { cause });
        }));
        if let Err(payload) = sent {
            let message = Some(format!("restarting {survivor:?}"));
            self.publish_caused_error(throwable_of(payload), message);
        }
    }

    /// `setFailedFatally` and `handleInvokeFailure(survivors, PostRestartException)`: the survivors are still suspended.
    fn fail_restart(
        self: &Arc<Self>,
        thrown: Throwable,
        original_cause: &Throwable,
        survivors: &[ActorRef],
    ) {
        self.st.lock().unwrap().failed = FailedInfo::FailedFatally; // setFailedFatally
        let failure = self.post_restart_failure(thrown, original_cause);
        self.fail(failure, None, survivors);
    }

    /// `FaultHandling.terminate`
    fn terminate(self: &Arc<Self>) {
        self.receive_timer.turn_off();
        self.unwatch_watched_actors();
        let kids = self.children.lock().unwrap().children();
        for k in &kids {
            self.stop_actor(k);
        }
        let (was_terminating, waiting) = {
            let mut ch = self.children.lock().unwrap();
            (ch.is_terminating(), ch.set_termination_reason())
        };
        if waiting {
            if !was_terminating {
                self.dispatcher.suspend(self); // suspendNonRecursive
                // `setFailed(self)`: no failure is propagated during shutdown, and no child is the perpetrator any more
                self.st.lock().unwrap().failed.set_failed(None);
                self.publish_lifecycle("stopping");
            }
        } else {
            *self.children.lock().unwrap() = Children::Terminated; // setTerminated()
            self.finish_terminate();
        }
    }

    /// `FaultHandling.finishTerminate` — the order of the steps matters.
    fn finish_terminate(self: &Arc<Self>) {
        {
            // an actor stopped while it restarts stops the instance it was replacing: that one is still Pekko's `_actor`
            let mut state = self.st.lock().unwrap();
            if let Some(replaced) = state.replaced_actor.take() {
                state.actor = Some(replaced);
            }
        }
        if let Err(thrown) = self.with_actor(|a, ctx| a.around_post_stop(ctx)) {
            let message = thrown.message.clone();
            self.publish_caused_error(thrown, message);
        }
        // "stopped" comes after the notifications and names the class of the instance, which leaves the cell first
        let stopped_class = self.st.lock().unwrap().actor_class;
        self.remove_actor();
        // `clearFieldsForTermination`: what is still deferred is forgotten, it does not even become a dead letter
        let forgotten = std::mem::take(&mut self.st.lock().unwrap().deferred);
        drop(forgotten); // outside the lock: it holds references
        // so is the cause of a restart that never finished: it may name this actor, which would keep the cell alive
        let abandoned = self.st.lock().unwrap().recreate_cause.take();
        drop_guarded(abandoned); // it may hold the last reference to a cell, and so the user's captures
        // a chain of `finally`: each step runs whatever the earlier ones threw, and the last thing thrown goes on, at the end,
        // to whoever called. Otherwise the parent could wait for a child that is gone, suspended for good
        let detached = catch_unwind(AssertUnwindSafe(|| self.dispatcher.unregister(self)));
        // AssertUnwindSafe, here and below: no lock of the cell is held across a send
        let parent_told = catch_unwind(AssertUnwindSafe(|| {
            self.parent
                .send_system(SystemMessage::DeathWatchNotification {
                    actor: self.self_ref(),
                    existence_confirmed: true,
                    address_terminated: false,
                });
        }));
        let watchers_told = catch_unwind(AssertUnwindSafe(|| self.tell_watchers_we_died()));
        let unwatched = catch_unwind(AssertUnwindSafe(|| self.unwatch_watched_actors()));
        self.publish_lifecycle_of(stopped_class, "stopped");
        // after the notifications: a watcher that was told may still find the props for a moment
        self.release_props();
        // the repointable reference holds this cell: let go of it so the pair can be freed (Pekko relies on the GC)
        let released = self
            .outer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        drop(released); // outside the lock: it may be the last reference to the repointable
        if let Err(thrown) = unwatched.and(watchers_told).and(parent_told).and(detached) {
            resume_unwind(thrown);
        }
    }

    /// The rest of `unregister`: close the mailbox and hand what is left to dead letters.
    fn detach_mailbox(self: &Arc<Self>) {
        // dispatcher.detach: close the mailbox, hand what is left to dead letters
        let leftovers = UnboundedMailbox.create();
        self.status.become_closed();
        let receiver = self.self_ref();
        // `cleanUp`; a producer that raced with the close drains for itself (Q-MBX-8). It is the user's code: `finishTerminate` is a
        // chain of `finally`, so what it throws stops nothing, and the actor is gone by the time it would be reported
        let cleaned = catch_unwind(AssertUnwindSafe(|| {
            self.queue.clean_up(&receiver, &*leftovers)
        }));
        drop_guarded(cleaned);
        let sys = self.system_queue.clean_up();
        for m in sys {
            self.dead_system_message(m);
        }
        while let Some(env) = leftovers.dequeue() {
            self.system.dead_letter_mailbox.enqueue(&receiver, env);
        }
    }

    // ---- children ----

    /// `reserveChild(name)` for the provider's guardians.
    pub(crate) fn reserve_child(&self, name: &str) {
        self.children
            .lock()
            .unwrap()
            .reserve(name)
            .expect("guardian names are unique");
    }

    /// `initChild(ref)`.
    pub(crate) fn init_child(&self, name: &str, child: ActorRef) {
        self.children.lock().unwrap().add(name, child);
    }

    fn random_name(&self) -> String {
        let mut name = String::from("$");
        base64_append(
            self.name_counter.fetch_add(1, Ordering::SeqCst) as i64,
            &mut name,
        );
        name
    }

    /// `makeChild` (`Children.scala:279-352`). `asynchronous` is Pekko's `async`: `context.actorOf` is synchronous (a started
    /// `LocalActorRef`, `async = false`) while `attachChild`, which `system.actorOf` uses, hands out a `RepointableActorRef` that
    /// this actor starts when it processes `Supervise` (`async = true`).
    pub(crate) fn attach_child(
        self: &Arc<Self>,
        props: Props,
        name: Option<&str>,
        asynchronous: bool,
    ) -> Result<ActorRef, ActorError> {
        self.attach_child_made_by(props, name, asynchronous, Self::make_repointed)
    }

    /// `newCell` of an actor made by `actorOf`: it fails when the user's mailbox type throws.
    fn make_repointed(
        system: &Arc<SystemInner>,
        props: Props,
        parent: ActorRef,
        path: ActorPath,
        outer: &ActorRef,
    ) -> Result<Arc<ActorCell>, Throwable> {
        Self::new_repointed(
            system,
            props.dispatcher_or(&system.dispatcher),
            props,
            parent,
            path,
            outer.clone(),
        )
    }

    pub(crate) fn attach_child_made_by(
        self: &Arc<Self>,
        props: Props,
        name: Option<&str>,
        asynchronous: bool,
        make_cell: CellMaker,
    ) -> Result<ActorRef, ActorError> {
        let name = match name {
            Some("") => {
                return Err(ActorError::new(
                    ErrorClass::InvalidActorName,
                    "actor name must not be empty",
                ));
            }
            Some(n) => {
                validate_path_element(n, None).map_err(ActorError::from)?;
                n.to_string()
            }
            None => self.random_name(),
        };
        // makeChild
        if self.children.lock().unwrap().is_terminating() {
            return Err(ActorError::new(
                ErrorClass::IllegalState,
                "cannot create children while terminating or terminated",
            ));
        }
        #[cfg(test)]
        child_reservation_race_tests::between_check_and_reservation(self);
        self.children.lock().unwrap().reserve(&name)?;
        let path = self.path.new_child(&name, new_uid());
        // `getMailboxType` runs before any reference exists (`LocalActorRefProvider.actorOf`); a failure releases the name (`makeChild`)
        // a deployment may replace the user's mailbox type, which may be held only here: it is let go of guarded, the name being
        // reserved already
        let replaced_mailbox = props.mailbox_type();
        let deploy = self.system.settings.deployer.lookup_path(&path);
        warn_about_ignored_router(&self.system, &path, deploy.as_ref());
        let dispatcher = dispatcher_id(deploy.as_ref(), props.dispatcher_id(), || {
            self.deployed_dispatcher_id()
        });
        let props = props.deployed_over(deploy.as_ref());
        drop_guarded(replaced_mailbox);
        let dispatcher_name = dispatcher.as_deref().unwrap_or(DEFAULT_DISPATCHER_ID);
        let mailbox_id = props.mailbox_id().to_owned();
        let configuration_failure = |cause: String| -> ActorError {
            self.children.lock().unwrap().unreserve(&name);
            ConfigurationError::caused_by(
                format!(
                    "configuration problem while creating [{path}] with dispatcher [{dispatcher_name}] and mailbox [{mailbox_id}]"
                ),
                cause,
            )
            .into()
        };
        // `hasDispatcher`, then the lookup, both before the mailbox (`ActorRefProvider.scala:710-720`)
        let selected = match select_dispatcher(&self.system, dispatcher.as_deref()) {
            Ok(selected) => selected,
            Err(DispatcherError::Problem(cause)) => return Err(configuration_failure(cause)),
            Err(DispatcherError::NotConfigured) => {
                self.children.lock().unwrap().unreserve(&name);
                return Err(ActorError::new(
                    ErrorClass::Configuration,
                    format!("Dispatcher [{dispatcher_name}] not configured for path {path}"),
                ));
            }
        };
        let mut props = props.with_dispatcher(dispatcher.clone().map(|id| DeployedDispatcher {
            id,
            section: selected.section.clone(),
            dispatcher: selected.dispatcher.clone(),
        }));
        if selected.has_mailbox_type {
            props = props.with_mailbox_of_dispatcher(&selected.section);
        }
        // selecting asks the user's mailbox type what it produces, so it can throw as well as refuse
        // AssertUnwindSafe: `props` is moved in and gone if it throws; the registered mailboxes are only read, and the one thing
        // changed so far, the reservation of the name, is undone by `configuration_failure`. No lock is held.
        let props = catch_unwind(AssertUnwindSafe(|| {
            props.resolve_mailbox(
                &self.system.settings.mailboxes,
                selected.mailbox_requirement,
            )
        }))
        .map_err(|payload| configuration_failure(throwable_of(payload).to_string()))?
        .map_err(|refused| configuration_failure(refused.to_string_like_throwable()))?;
        if asynchronous {
            // `provider.actorOf(..., async = true)`: a `RepointableActorRef`, which tells the supervisor (this actor) to `Supervise` it
            let child_ref = ActorRef(RepointableActorRef::for_actor(
                path.clone(),
                self.self_ref(),
                {
                    let (system, parent) = (self.system.clone(), self.self_ref());
                    Box::new(move |outer: &ActorRef| {
                        // `point(catchFailures = true)`: what `newCell` throws is not lost, the actor fails to initialise instead
                        make_cell(&system, props.clone(), parent.clone(), path.clone(), outer)
                            .unwrap_or_else(|failure| {
                                ActorCell::new_with_failure(
                                    &system,
                                    props,
                                    parent,
                                    path,
                                    outer.clone(),
                                    failure,
                                )
                            })
                    })
                },
                PushPolicy {
                    timeout: self.system.settings.unstarted_push_timeout,
                    events: self.system.events.clone(),
                    dead_letters: self.system.dead_letters.clone(),
                },
            ));
            self.system_dispatch(SystemMessage::Supervise {
                child: child_ref.clone(),
                is_async: true,
            });
            self.inherit_suspension(&child_ref);
            self.children.lock().unwrap().init_child(&child_ref);
            Ok(child_ref)
        } else {
            // `async = false`: a `LocalActorRef` whose cell is attached to the dispatcher right now
            let child = ActorCell::new_local(
                &self.system,
                selected.dispatcher,
                props,
                self.self_ref(),
                path.clone(),
            )
            // `new LocalActorRef` creates the mailbox inside the same `try` of the provider; nothing is registered yet
            .map_err(|thrown| configuration_failure(thrown.to_string()))?;
            let child_ref = child.self_ref();
            self.inherit_suspension(&child_ref);
            self.children.lock().unwrap().init_child(&child_ref);
            // `actor.start()` is after `initChild` and outside the `try` that unreserves the name: the caller gets the exception,
            // the name stays taken and the child stays registered (`Children.scala:317-350`)
            if child.start().is_err() {
                throw(rejected_execution());
            }
            Ok(child_ref)
        }
    }

    /// `makeChild`: the child gets one `Suspend` for every suspension of this actor (`if (mailbox ne null) { ... actor.suspend() }`).
    fn inherit_suspension(&self, child: &ActorRef) {
        for _ in 0..self.status.suspend_count() {
            child.send_system(SystemMessage::Suspend);
        }
    }

    /// `ActorCell.supervise`: the first thing a new child sends. A child nobody reserved a name for is reported; a registered
    /// asynchronous one is started now, in this actor's turn (`handleSupervise` → `point`). Ignored while this actor terminates.
    fn supervise(self: &Arc<Self>, child: ActorRef, is_async: bool) {
        let registered = {
            let mut children = self.children.lock().unwrap();
            if children.is_terminating() {
                return;
            }
            children.init_child(&child)
        };
        if !registered {
            self.publish_error(format!(
                "received Supervise from unregistered child {child:?}, this will not end well"
            ));
        } else if is_async && let Some(repointable) = child.0.as_repointable() {
            // `handleSupervise` → `point`: `cell.start()` is outside `catchFailures`, so a rejected attach fails this actor
            // (`systemInvoke`'s `handleInvokeFailure(Nil, e)`), not the new one
            if repointable.point().is_err() {
                self.handle_invoke_failure(rejected_execution());
            }
        }
    }

    /// `ActorCell.stop(actor)` (`Children.scala:132-145`): mark a child as about to die, then ask the actor to terminate. A child that
    /// has not started (`RepointableRef.isStarted` is false) is not marked: it only gets its `Terminate`, so this actor never waits for a
    /// termination that cannot happen until the child is pointed (oracle cases `MBX-UT-03`, `MBX-UT-06`).
    pub(crate) fn stop_actor(&self, actor: &ActorRef) {
        let may_wait_for_death = actor.0.as_repointable().is_none_or(|r| r.is_started());
        {
            let mut ch = self.children.lock().unwrap();
            if may_wait_for_death && ch.get_by_ref(actor).is_some() {
                ch.shall_die(actor);
            }
        }
        actor.stop();
    }

    fn handle_child_terminated(self: &Arc<Self>, child: &ActorRef) {
        self.st.lock().unwrap().restart_stats.remove(child);
        let change = self.children.lock().unwrap().remove(child);
        // `strategy.handleChildTerminated` is user code, and so is asking for the strategy; what either throws fails this
        // actor and the pending stop, restart or creation goes on
        let children = self.supervised_children();
        let told = self.current_strategy().map(|strategy| {
            strategy.and_then(|strategy| {
                let told = self.run_hook(|context| {
                    let hooks = strategy.hooks();
                    hooks.handle_child_terminated(context, child, &children);
                });
                drop_guarded(strategy);
                told
            })
        });
        if let Some(Err(thrown)) = told {
            let message = Some("handleChildTerminated failed".to_owned());
            self.publish_caused_error(thrown.clone(), message);
            self.fail(thrown, self.current_failed_child(), &[]);
        }
        match change {
            Some(SuspendReason::Termination) => self.finish_terminate(),
            Some(SuspendReason::Recreation) => {
                let cause = self.st.lock().unwrap().recreate_cause.take(); // the guard must not outlive this statement
                if let Some(cause) = cause {
                    self.finish_recreate(cause);
                }
            }
            Some(SuspendReason::Creation) => self.finish_create(),
            _ => {}
        }
    }

    // ---- death watch ----

    /// `context.watch(subject)`, or `watchWith` when there is a `custom` termination message.
    pub(crate) fn watch(self: &Arc<Self>, subject: &ActorRef, custom: Option<CustomTermination>) {
        let me = self.self_ref();
        if *subject == me {
            return;
        }
        let previous = self.st.lock().unwrap().watching.get(subject).cloned();
        if let Some(previous) = previous {
            // outside the lock: it runs the `PartialEq` of the user, and may throw
            check_watching_same(&me, subject, previous.as_ref(), custom.as_ref());
            return;
        }
        // nothing is refused: it was just looked up, and only this actor's turn adds to `watching`
        let _refused = self
            .st
            .lock()
            .unwrap()
            .watching
            .insert(subject.clone(), custom);
        subject.send_system(SystemMessage::Watch {
            watchee: subject.clone(),
            watcher: me,
        });
    }

    /// Removes `subject` from `watching`: `None` if it was not watched, otherwise its custom message, if any.
    fn stop_watching(&self, subject: &ActorRef) -> Option<Option<CustomTermination>> {
        self.st.lock().unwrap().watching.remove(subject)
    }

    /// `context.unwatch(subject)`: also cancels a `Terminated` that is already queued.
    pub(crate) fn unwatch(self: &Arc<Self>, subject: &ActorRef) {
        let me = self.self_ref();
        if *subject != me && self.stop_watching(subject).is_some() {
            subject.send_system(SystemMessage::Unwatch {
                watchee: subject.clone(),
                watcher: me,
            });
        }
        // bound, not discarded: a user's message is dropped only after the lock is released
        let _cancelled = self.st.lock().unwrap().terminated_queued.remove(subject);
    }

    /// `addWatcher` (`DeathWatch.scala:183-198`): the `Watch` system message. Exactly one of its two parties is this actor.
    fn add_watcher(self: &Arc<Self>, watchee: ActorRef, watcher: ActorRef) {
        let me = self.self_ref();
        let (watchee_self, watcher_self) = (watchee == me, watcher == me);
        if watchee_self && !watcher_self {
            let added = {
                let mut st = self.st.lock().unwrap();
                st.watched_by.insert(watcher.clone(), ()).is_none()
            };
            if added && self.system.settings.debug_lifecycle {
                self.publish_lifecycle(&format!("now watched by {watcher:?}"));
            }
        } else if !watchee_self && watcher_self {
            self.watch(&watchee, None);
        } else {
            self.publish_illegal_watch("Watch", &watchee, &watcher);
        }
    }

    /// `remWatcher` (`DeathWatch.scala:201-216`): the `Unwatch` system message.
    fn rem_watcher(self: &Arc<Self>, watchee: ActorRef, watcher: ActorRef) {
        let me = self.self_ref();
        let (watchee_self, watcher_self) = (watchee == me, watcher == me);
        if watchee_self && !watcher_self {
            let removed = self
                .st
                .lock()
                .unwrap()
                .watched_by
                .remove(&watcher)
                .is_some();
            if removed && self.system.settings.debug_lifecycle {
                self.publish_lifecycle(&format!("no longer watched by {watcher:?}"));
            }
        } else if !watchee_self && watcher_self {
            self.unwatch(&watchee);
        } else {
            self.publish_illegal_watch("Unwatch", &watchee, &watcher);
        }
    }

    /// The `Warning` for a `Watch`/`Unwatch` that names this actor in both places or in neither.
    fn publish_illegal_watch(&self, kind: &str, watchee: &ActorRef, watcher: &ActorRef) {
        let me = self.self_ref();
        let warning = WarningEvent {
            log_source: self.path.to_string(),
            log_class: self.log_class(),
            message: Some(format!(
                "BUG: illegal {kind}({watchee:?},{watcher:?}) for {me:?}"
            )),
        };
        self.publish_unguarded(|events| events.publish_warning(warning));
    }

    // ---- children lookup ----

    /// `context.child(name)`.
    pub(crate) fn child(&self, name: &str) -> Option<ActorRef> {
        self.children.lock().unwrap().get_by_name(name)
    }

    /// `context.children`.
    pub(crate) fn children(&self) -> Vec<ActorRef> {
        self.children.lock().unwrap().children()
    }

    fn watched_actor_terminated(
        self: &Arc<Self>,
        actor: ActorRef,
        existence_confirmed: bool,
        address_terminated: bool,
    ) {
        let watched = self.stop_watching(&actor);
        if let Some(custom) = watched
            && !self.children.lock().unwrap().is_terminating()
        {
            // `terminatedQueuedFor`: a registration made while one is already queued does not replace it
            let _refused = match self
                .st
                .lock()
                .unwrap()
                .terminated_queued
                .entry(actor.clone())
            {
                Entry::Vacant(slot) => {
                    slot.insert(custom);
                    None
                }
                Entry::Occupied(_) => Some(custom),
            };
            self.self_ref().tell_any(
                Arc::new(Terminated {
                    actor: actor.clone(),
                    existence_confirmed,
                    address_terminated,
                }),
                Some(actor.clone()),
            );
        }
        let is_child = self.children.lock().unwrap().get_by_ref(&actor).is_some();
        if is_child {
            self.handle_child_terminated(&actor);
        }
    }

    fn tell_watchers_we_died(self: &Arc<Self>) {
        let watchers = std::mem::take(&mut self.st.lock().unwrap().watched_by);
        let me = self.self_ref();
        // those of other nodes first, so that a remote daemon does not go before they were told (`DeathWatch.scala:144-158`)
        let (local, remote): (Vec<_>, Vec<_>) = watchers
            .into_ordered()
            .map(|(watcher, ())| watcher)
            .partition(|watcher| watcher.0.is_local());
        for w in remote.into_iter().chain(local) {
            // the parent receives a DeathWatchNotification by default
            if w != self.parent {
                w.send_system(SystemMessage::DeathWatchNotification {
                    actor: me.clone(),
                    existence_confirmed: true,
                    address_terminated: false,
                });
            }
        }
    }

    fn unwatch_watched_actors(self: &Arc<Self>) {
        let (watching, _queued) = {
            let mut st = self.st.lock().unwrap();
            let queued = std::mem::take(&mut st.terminated_queued);
            (std::mem::take(&mut st.watching), queued)
        };
        let me = self.self_ref();
        for (w, _) in watching.into_ordered() {
            w.send_system(SystemMessage::Unwatch {
                watchee: w.clone(),
                watcher: me.clone(),
            });
        }
    }
}

impl Dispatcher {
    /// `MessageDispatcher.register` (`AbstractDispatcher.scala:269-272`), the first half of `attach`: one inhabitant more.
    pub(crate) fn register(&self, cell: &ActorCell) {
        #[cfg(test)]
        self.calls
            .lock()
            .unwrap()
            .push(format!("register {}", cell.path.name()));
        self.add_inhabitants(1, cell);
    }

    /// `MessageDispatcher.unregister` (`AbstractDispatcher.scala:279-284`), what `detach` does: one inhabitant less, then the mailbox is
    /// closed. An imbalance throws before the mailbox is touched, so it stays open. The shutdown check of `detach` is not ported (S-B).
    pub(crate) fn unregister(&self, cell: &Arc<ActorCell>) {
        #[cfg(test)]
        self.calls
            .lock()
            .unwrap()
            .push(format!("unregister {}", cell.path.name()));
        self.add_inhabitants(-1, cell);
        cell.detach_mailbox();
    }

    /// `addInhabitants` (`AbstractDispatcher.scala:158-169`): the count changes first; below zero the corruption is reported
    /// (`reportFailure`, on the event stream of `cell`'s system: the dispatcher has none of its own) and thrown.
    fn add_inhabitants(&self, add: i64, cell: &ActorCell) {
        if self.inhabitants.fetch_add(add, Ordering::SeqCst) + add >= 0 {
            return;
        }
        let corrupted = Throwable::illegal_state(
            "ACTOR SYSTEM CORRUPTED!!! A dispatcher can't have less than 0 inhabitants!",
        );
        report_dispatch_failure(
            &cell.system.events,
            ErrorEvent {
                cause: corrupted.clone(),
                log_source: DISPATCHER_CLASS.to_owned(),
                log_class: DISPATCHER_CLASS.to_owned(),
                message: corrupted.message().map(str::to_owned),
            },
        );
        throw(corrupted);
    }

    /// `MessageDispatcher.suspend` (`AbstractDispatcher.scala:316-323`): after the call no new message is processed for `cell`.
    pub(crate) fn suspend(&self, cell: &ActorCell) {
        #[cfg(test)]
        self.calls
            .lock()
            .unwrap()
            .push(format!("suspend {}", cell.path.name()));
        if cell.runs_on(self) {
            cell.status.suspend();
        }
    }

    /// `MessageDispatcher.resume` (`AbstractDispatcher.scala:326-332`): when the last suspension is lifted the mailbox is registered for
    /// execution again. A rejected registration is already reported by `register_for_execution`; as for the registration that ends a
    /// turn, nothing unwinds from here. Unobservable today: every caller runs while a system message is processed, inside a `Scheduled` turn,
    /// `set_as_scheduled` fails and nothing is submitted; only `has_messages` is asked (see `resume_after_failure`). Q still open.
    pub(crate) fn resume(&self, cell: &Arc<ActorCell>) {
        if cell.runs_on(self) && cell.status.resume() {
            let _ = cell.register_for_execution(false, false);
        }
        #[cfg(test)]
        self.calls
            .lock()
            .unwrap()
            .push(format!("resume {}", cell.path.name()));
    }
}

#[cfg(test)]
#[path = "envelope_identity_cell_tests.rs"]
mod envelope_identity_cell_tests;

#[cfg(test)]
#[path = "dispatcher_suspension_tests.rs"]
mod dispatcher_suspension_tests;

#[cfg(test)]
#[path = "death_notification_tests.rs"]
mod death_notification_tests;

#[cfg(test)]
#[path = "child_reservation_race_tests.rs"]
mod child_reservation_race_tests;

#[cfg(test)]
#[path = "deferred_system_message_tests.rs"]
mod deferred_system_message_tests;

#[cfg(test)]
mod logged_message_tests {
    use super::*;

    /// `logFailure` matches by subtype: a declared subclass of either class is treated like the class itself.
    #[test]
    fn subclasses_of_the_initialization_and_invocation_exceptions_are_looked_through() {
        let of = |superclass: &str, message: &str| {
            Throwable::new("a.Sub", Some(message)).with_superclasses([superclass])
        };
        let inner = of("java.lang.reflect.InvocationTargetException", "wrapper")
            .with_cause(Throwable::illegal_state("target"));
        let init = "org.apache.pekko.actor.ActorInitializationException";
        assert_eq!(
            logged_message(&of(init, "outer").with_cause(inner)),
            Some("target".to_owned())
        );
        assert_eq!(
            logged_message(&of("java.lang.Exception", "outer").with_cause(of(init, "cause"))),
            Some("outer".to_owned())
        );
    }
}

#[cfg(test)]
mod terminated_props_tests {
    use super::*;
    use std::time::Duration;

    /// `LocalActorRefProviderSpec.scala:109-129`: the props of a terminated cell are `terminatedProps`, whose factory throws.
    #[test]
    fn a_terminated_cell_has_props_that_make_no_actor() {
        let system = crate::actor::system::ActorSystem::create("terminated-props").unwrap();
        let cell = system.0.guardian.get().unwrap().clone();
        system
            .terminate()
            .wait(Duration::from_secs(10))
            .unwrap()
            .ok();
        let props = cell.props();
        let thrown = catch_unwind(AssertUnwindSafe(|| props.new_actor(&cell)))
            .map(drop)
            .map_err(throwable_of)
            .unwrap_err();
        assert_eq!(
            thrown.to_string(),
            "org.apache.pekko.actor.IllegalActorStateException: This Actor has been terminated"
        );
    }
}

#[cfg(test)]
mod reporter_class_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_reporter_is_the_class_of_the_instance_when_there_is_one() {
        assert_eq!(reporter_class(Some("my::Actor")), "my::Actor");
    }

    #[test]
    fn without_an_instance_the_reporter_is_the_actor_trait() {
        assert_eq!(reporter_class(None), "org.apache.pekko.actor.Actor");
    }

    #[test]
    fn a_message_is_named_by_the_jvm_class_it_stands_for() {
        let system = crate::actor::system::ActorSystem::create("t-message-class").unwrap();
        let (actor, cause) = (system.dead_letters(), Throwable::illegal_state("x"));
        let (correlation_id, actor_ref) = (Arc::new(1_u8), None);
        #[rustfmt::skip] // one case per line
        let cases: [(AnyMessage, &str); 8] = [
            (Arc::new("text"), "java.lang.String"),
            (Arc::new(String::new()), "java.lang.String"),
            (Arc::new(Kill), "org.apache.pekko.actor.Kill$"),
            (Arc::new(ActorIdentity { correlation_id, actor_ref }), "org.apache.pekko.actor.ActorIdentity"),
            (Arc::new(Terminated { actor: actor.clone(), existence_confirmed: true, address_terminated: false }), "org.apache.pekko.actor.Terminated"),
            (Arc::new(Failed { child: actor, cause }), "org.apache.pekko.dispatch.sysmsg.Failed"),
            (Arc::new(ReceiveTimeout { timeout: Duration::from_millis(1) }), "org.apache.pekko.actor.ReceiveTimeout"),
            (Arc::new(1_u8), "?"), // a user type has no JVM class (Q-CELL-6)
        ];
        for (message, class) in cases {
            assert_eq!(message_class(&message), class);
        }
    }
}

#[cfg(test)]
mod terminating_survivor_tests {
    use super::*;
    use crate::actor::system::ActorSystem;
    use std::sync::atomic::AtomicUsize;

    /// A chain of actors, one per depth: "fail" throws, anything else blocks until the test lets go of the gate of its depth.
    #[derive(Clone)]
    struct Chain {
        depth: usize,
        born: Arc<Mutex<Vec<ActorRef>>>,
        gates: Arc<[Mutex<()>; 4]>,
        blocked: Arc<AtomicUsize>,
    }

    impl Actor for Chain {
        fn pre_start(&mut self, ctx: &mut ActorContext) {
            self.born.lock().unwrap().push(ctx.self_ref());
            if self.depth > 0 {
                let next = Chain {
                    depth: self.depth - 1,
                    ..self.clone()
                };
                ctx.actor_of(Props::new(move || next.clone())).unwrap();
            }
        }
        fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> bool {
            if msg.downcast_ref::<&str>() == Some(&"fail") {
                throw(Throwable::illegal_state("fail"));
            }
            self.blocked.fetch_add(1, Ordering::SeqCst);
            drop(self.gates[self.depth].lock().unwrap());
            true
        }
    }

    fn wait_for(what: &str, condition: impl Fn() -> bool) {
        let started = std::time::Instant::now();
        while !condition() {
            assert!(started.elapsed().as_secs() < 10, "timed out: {what}");
            std::thread::yield_now();
        }
    }

    /// An actor stopped while its parent still decides about its failure gets `Recreate` as a terminating one: `faultResume(null)`,
    /// which resumes its children too and does not clear `failed`.
    #[test]
    fn recreate_of_a_terminating_actor_resumes_its_children_and_keeps_it_failed() {
        let system = ActorSystem::create("t-terminating-survivor").unwrap();
        let root = Chain {
            depth: 3,
            born: Arc::default(),
            gates: Arc::default(),
            blocked: Arc::default(),
        };
        let (born, gates, blocked) = (root.born.clone(), root.gates.clone(), root.blocked.clone());
        let top = system.actor_of(Props::new(move || root.clone())).unwrap();
        wait_for("chain", || born.lock().unwrap().len() == 4);
        let born = born.lock().unwrap().clone();
        let (failing, child, leaf) = (&born[1], &born[2], &born[3]);
        let suspended = |actor: &ActorRef, times: u8| {
            let view = actor.mailbox_view();
            view.contains(&format!("suspendCount={times} "))
        };
        let deciding = gates[3].lock().unwrap();
        let held = gates[0].lock().unwrap();
        leaf.tell("block", None);
        top.tell("block", None);
        wait_for("top and leaf busy", || blocked.load(Ordering::SeqCst) == 2);
        failing.tell("fail", None);
        wait_for("failed", || suspended(failing, 1) && suspended(child, 1));
        failing.stop();
        wait_for("stopping", || suspended(failing, 2) && suspended(child, 2));
        drop(deciding); // `top` now decides: restart
        wait_for("resumed", || suspended(failing, 1) && suspended(child, 1));
        assert!(failing.is_failed());
        drop(held);
    }
}

#[cfg(test)]
mod fault_create_tests {
    use super::*;
    use crate::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
    use crate::actor::system::ActorSystem;
    use std::sync::mpsc::{Sender, channel};

    /// The cell of the child whose factory failed and the reference of its parent, until the parent decides.
    type Born = Arc<Mutex<Option<(Arc<ActorCell>, ActorRef)>>>;

    /// Its only child fails to be created. Deciding about that, it records itself, an actor other than the child, as the child's
    /// perpetrator (no public path does) and answers `Restart`; it reports every cause it decides about.
    struct Parent(Born, Sender<Throwable>);

    impl Actor for Parent {
        fn pre_start(&mut self, ctx: &mut ActorContext) {
            let (born, parent) = (self.0.clone(), ctx.self_ref());
            let child = Props::new_with_context(move |child_ctx: &mut ActorContext| -> Parent {
                *born.lock().unwrap() = Some((child_ctx.cell.clone(), parent.clone()));
                crate::actor::fault::throw(Throwable::illegal_state("ctor"))
            });
            ctx.actor_of(child).unwrap();
        }
        fn supervisor_strategy(&self) -> SupervisorStrategy {
            let (born, report) = (self.0.clone(), self.1.clone());
            OneForOneStrategy::new(-1, move |cause: &Throwable| {
                report.send(cause.clone()).unwrap();
                let Some((child, parent)) = born.lock().unwrap().take() else {
                    return Directive::Stop;
                };
                assert_ne!(parent, child.self_ref());
                child.st.lock().unwrap().failed.set_failed(Some(parent));
                Directive::Restart
            })
            .into()
        }
        fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> bool {
            false
        }
    }

    /// `assert(perpetrator == self)`: an actor is created again only because of a failure of its own. The `AssertionError` is a
    /// failure of the actor like any other, so its supervisor decides about it (`systemInvoke`).
    #[test]
    fn creating_again_for_a_failure_of_another_actor_fails_the_actor() {
        let (report, reported) = channel();
        let born = Born::default();
        let system = ActorSystem::create("t-fault-create").unwrap();
        let parent = Props::new(move || Parent(born.clone(), report.clone()));
        system.actor_of(parent).unwrap();
        let next = || reported.recv_timeout(std::time::Duration::from_secs(10));
        next().expect("the failed creation");
        let refused = next().expect("the refused second creation");
        assert_eq!(
            refused.to_string(),
            "java.lang.AssertionError: assertion failed"
        );
        assert!(refused.is_a("java.lang.Error") && !refused.is_a("java.lang.Exception"));
    }
}

#[cfg(test)]
mod no_stack_trace_text_tests {
    use super::*;

    /// `Logging.stackTraceFor` (`Logging.scala:1165-1167`); `ActorKilledException` is `NoStackTrace` (`Actor.scala:177`).
    #[test]
    fn a_no_stack_trace_exception_is_named_with_its_message_and_any_other_adds_nothing() {
        let killed = "org.apache.pekko.actor.ActorKilledException";
        assert_eq!(
            no_stack_trace_text(&Throwable::new(killed, Some("Kill"))),
            format!(" ({killed}: Kill)")
        );
        let silent =
            Throwable::new("a.Quiet", None).with_superclasses(["scala.util.control.NoStackTrace"]);
        assert_eq!(no_stack_trace_text(&silent), " (a.Quiet: null)");
        assert_eq!(no_stack_trace_text(&Throwable::illegal_state("boom")), "");
    }
}
