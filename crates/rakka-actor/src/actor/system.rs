// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala and actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala (Apache-2.0).
//! `ActorSystem` (local, Classic): provider, guardians and the termination chain.
//! Follows `ActorSystem.scala` and `LocalActorRefProvider` in `ActorRefProvider.scala`.

use crate::actor::ConfigurationError;
use crate::actor::failure::Failure;
use crate::dispatch::message_queue::UnboundedMailbox;
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::time::Duration;

use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::cell::{ActorCell, DEFAULT_DISPATCHER_ID, LocalActorRef};
use crate::actor::props::{
    Actor, ActorContext, ActorIdentity, AnyMessage, Handled, Identify, Props,
};
use crate::actor::scheduler::{ParkWaiter, Scheduler, TimerHooks, Waiter};
use crate::actor::selection::ActorSelection;
use crate::actor::supervision::{
    Directive, OneForOneStrategy, SupervisorStrategies, SupervisorStrategy,
};
use crate::actor::termination::TerminationCallbacks;
use crate::actor::{ActorError, ErrorClass};
use crate::actor::{ActorPath, Address, Deployer, DeployerError};
use crate::dispatch::dead_letter_mailbox::DeadLetterMailbox;
use crate::dispatch::dispatcher::{Dispatcher, Executor};
use crate::dispatch::dispatchers::Dispatchers;
use crate::dispatch::mailboxes::Mailboxes;
use crate::dispatch::queue_semantics::MessageQueueSemantics;
use crate::dispatch::sysmsg::{StopChild, SystemMessage, Terminated};
use crate::dispatch::turn::TurnPolicy;
use crate::event::unhandled_forwarder::{UNHANDLED_FORWARDER_NAME, UnhandledForwarder};
use crate::event::{Activity, Channel, DeadLetter, ErrorEvent, EventStream, SuppressedDeadLetter};
use crate::util::clock::{Clock, NanoClock};

/// A write-once value other threads can wait for (`Promise`/`Future`).
pub struct Promise<T> {
    value: Mutex<Option<T>>,
    cv: Condvar,
}

impl<T: Clone> Promise<T> {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Promise {
            value: Mutex::new(None),
            cv: Condvar::new(),
        })
    }

    /// `trySuccess`: idempotent.
    pub(crate) fn complete(&self, v: T) {
        let mut g = self.value.lock().unwrap();
        if g.is_none() {
            *g = Some(v);
            self.cv.notify_all();
        }
    }

    pub fn is_completed(&self) -> bool {
        self.value.lock().unwrap().is_some()
    }

    /// Blocks until completed or the timeout elapses.
    pub fn wait(&self, timeout: Duration) -> Option<T> {
        let g = self.value.lock().unwrap();
        let (g, _) = self
            .cv
            .wait_timeout_while(g, timeout, |v| v.is_none())
            .unwrap();
        g.clone()
    }
}

/// `whenTerminated`: a `Future[Terminated]`, so one outcome: `wait` gives `None` on timeout, `Some(Ok(Terminated))` or `Some(Err(error))`. It fails
/// through the walker's `stop()` after a guardian failed (`terminationPromise.completeWith(causeOfTermination.future)`, `ActorRefProvider.scala:467`;
/// production does not reach it: a failed root guardian leaves the future pending, Q-SYS-12), or when stopping the scheduler is ended by a task
/// (`ActorSystem.scala:1193-1196,1354`; no task does it until S-B1), replacing any earlier outcome.
pub type TerminationFuture = Arc<Promise<Result<Terminated, TerminationError>>>;

/// What the cause of a [`TerminationError`] says, read with `source()` (Q-SYS-11).
#[derive(Debug, Clone)]
pub struct TerminationCause(Failure);

impl fmt::Display for TerminationCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl Error for TerminationCause {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.0.as_error().source()
    }
}

/// Why `whenTerminated` failed. The cause is its `source()`.
#[derive(Debug, Clone)]
pub enum TerminationError {
    /// The system was stopped after a guardian failed. A failed root guardian leaves `when_terminated` pending, as in Pekko, so
    /// production does not build this variant today (Q-SYS-12).
    GuardianFailed(TerminationCause),
    /// A task ended the closing of the scheduler (Q-SCH-15). No task of production does until S-B1 (Q-SYS-12).
    SchedulerStopped(TerminationCause),
}

impl TerminationError {
    pub(crate) fn guardian_failed(cause: Failure) -> Self {
        Self::GuardianFailed(TerminationCause(cause))
    }

    pub(crate) fn scheduler_stopped(cause: Failure) -> Self {
        Self::SchedulerStopped(TerminationCause(cause))
    }
}

impl fmt::Display for TerminationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::GuardianFailed(_) => "a guardian failed and the system shut down",
            Self::SchedulerStopped(_) => "a task ended the closing of the scheduler",
        })
    }
}

impl Error for TerminationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::GuardianFailed(cause) | Self::SchedulerStopped(cause) => Some(cause),
        }
    }
}

/// `registerOnTermination` after the system terminated, so also from a callback. It is not a failure of the termination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyTerminated;

impl fmt::Display for AlreadyTerminated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ActorSystem already terminated.")
    }
}

impl Error for AlreadyTerminated {}

/// The few `pekko.actor.default-dispatcher` settings the port supports (no HOCON `Config` yet).
#[derive(Debug, Clone)]
pub struct Settings {
    /// Number of dispatcher threads (Pekko's default is a fork-join pool with `parallelism-min = 8`).
    pub parallelism: usize,
    /// Messages an actor processes per turn (`pekko.actor.default-dispatcher.throughput`).
    pub throughput: usize,
    /// `pekko.actor.default-dispatcher.throughput-deadline-time`: a turn also ends once this much time has passed since it began.
    /// Zero (the default) or less than a millisecond means no deadline.
    pub throughput_deadline_time: Duration,
    /// `pekko.actor.unstarted-push-timeout`: how long a send to an actor that is being started waits for the reference's lock before
    /// the message becomes a dead letter. Zero does not wait (the JVM treats a negative timeout like zero; `Duration` cannot be negative).
    pub unstarted_push_timeout: Duration,
    /// `pekko.actor.default-dispatcher.mailbox-requirement`: the semantics the default dispatcher requires of the queue of every actor
    /// that runs on it (all of them until `Props` can select a dispatcher). `None` is the empty string: no requirement.
    pub mailbox_requirement: Option<MessageQueueSemantics>,
    /// The mailbox ids that `Props::with_mailbox_id` can select (`Mailboxes`).
    pub mailboxes: Mailboxes,
    /// The deployments (`pekko.actor.deployment`, or added with [`Deployer::deploy`]) that `actorOf` looks up by the path of the new actor.
    /// Clones of the settings share this one deployer, as one system shares its own.
    pub deployer: Arc<Deployer>,
    /// `pekko.actor.guardian-supervisor-strategy`: the name of the configurator of the strategy of `/user`. A name that
    /// [`supervisor_strategies`](Self::supervisor_strategies) does not know is a `ConfigurationException` of `ActorSystem` creation.
    pub guardian_supervisor_strategy: String,
    /// The configurators `guardian_supervisor_strategy` can name: Pekko's two and the registered ones.
    pub supervisor_strategies: SupervisorStrategies,
    /// `pekko.actor.debug.lifecycle`: actors publish a [`DebugEvent`](crate::event::DebugEvent) of what happens to them.
    pub debug_lifecycle: bool,
    /// `pekko.actor.debug.unhandled`: every `UnhandledMessage` is also published as a
    /// [`DebugEvent`](crate::event::DebugEvent).
    pub debug_unhandled: bool,
    /// `pekko.scheduler.tick-duration` (`TickDuration` of the scheduler): the delays of the scheduler are multiples of it.
    pub scheduler_tick_duration: Duration,
    /// `pekko.scheduler.ticks-per-wheel` (`WheelSize` of the scheduler): a power of two, more than zero.
    pub scheduler_ticks_per_wheel: usize,
    /// `pekko.scheduler.shutdown-timeout`: how long closing the scheduler, the last step of termination, waits for the timer
    /// thread to stop; past it the termination goes on without the pending tasks and reports a `TimeoutException`.
    pub scheduler_shutdown_timeout: Duration,
}

impl Settings {
    /// The runtime settings that the configuration decides: `pekko.actor.unstarted-push-timeout`,
    /// `pekko.actor.guardian-supervisor-strategy`, `pekko.actor.debug.lifecycle` and the deployments of
    /// `pekko.actor.deployment` (an invalid one is an error, as at the start of a Pekko system). The dispatcher's keys
    /// are not read here and keep their defaults: [`ActorSystem::create_from_config`] reads them.
    /// A negative timeout is zero, as the JVM's `tryLock` treats it.
    pub fn from_config(config: &crate::config::Settings) -> Result<Settings, DeployerError> {
        let unstarted_push_timeout = u64::try_from(config.unstarted_push_timeout.as_nanos())
            .map_or(Duration::ZERO, Duration::from_nanos);
        Ok(Settings {
            debug_lifecycle: config.debug_lifecycle,
            debug_unhandled: config.debug_unhandled_message,
            guardian_supervisor_strategy: config.supervisor_strategy_class.clone(),
            unstarted_push_timeout,
            deployer: Arc::new(Deployer::from_settings(config)?),
            ..Settings::default()
        })
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            parallelism: 8,
            throughput: 5,
            throughput_deadline_time: Duration::ZERO,
            unstarted_push_timeout: Duration::from_secs(10),
            mailbox_requirement: None,
            mailboxes: Mailboxes::new(),
            deployer: Arc::new(Deployer::new()),
            guardian_supervisor_strategy: SupervisorStrategies::DEFAULT.to_owned(),
            supervisor_strategies: SupervisorStrategies::default(),
            debug_lifecycle: false,
            debug_unhandled: false,
            scheduler_tick_duration: Duration::from_millis(10),
            scheduler_ticks_per_wheel: 512,
            scheduler_shutdown_timeout: Duration::from_secs(5),
        }
    }
}

pub(crate) struct SystemInner {
    pub name: String,
    pub settings: Settings,
    pub events: Arc<EventStream>,
    pub dispatcher: Arc<Dispatcher>,
    pub(crate) scheduler: Arc<Scheduler>,
    root_path: ActorPath,
    root_guardian: OnceLock<Arc<ActorCell>>,
    pub(crate) guardian: OnceLock<Arc<ActorCell>>,
    pub(crate) system_guardian: OnceLock<Arc<ActorCell>>,
    pub dead_letters: ActorRef,
    /// `Mailboxes.deadLetterMailbox`: where a closed mailbox sends its user and system messages.
    pub dead_letter_mailbox: DeadLetterMailbox,
    termination: Arc<TerminationCallbacks>,
    terminating: AtomicBool,
    /// `settings` of a system created from a configuration.
    pub(crate) config_settings: OnceLock<Box<crate::config::Settings>>,
    /// The dispatchers other than the default one.
    pub(crate) dispatchers: Dispatchers,
    /// The bubble walker, for the tests that look at its state.
    #[cfg(test)]
    pub(crate) walker: OnceLock<Arc<BubbleWalker>>,
}

impl SystemInner {
    pub(crate) fn root_guardian(&self) -> ActorRef {
        self.root_guardian.get().expect("initialised").self_ref()
    }
}

/// `ActorIdentity(messageId, None)`: what `deadLetters` answers to the `Identify` of an actor that is not there.
fn tell_no_such_actor(identify: &Identify, asker: &ActorRef, reply_sender: Option<ActorRef>) {
    let identity = ActorIdentity {
        correlation_id: identify.message_id.clone(),
        actor_ref: None,
    };
    asker.tell_any(Arc::new(identity), reply_sender);
}

/// The system did not get the threads of `dispatcher` (Pekko throws an `OutOfMemoryError` of the JVM here).
fn no_threads(dispatcher: &str, error: &std::io::Error) -> ActorError {
    ActorError::new(
        ErrorClass::Configuration,
        format!("cannot create the threads of dispatcher [{dispatcher}]: {error}"),
    )
}

/// The system name must match `^[a-zA-Z0-9][a-zA-Z0-9-_]*$`.
pub(crate) fn check_name(name: &str) -> Result<(), ActorError> {
    let mut chars = name.chars();
    if matches!(chars.next(), Some(c) if c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Ok(());
    }
    Err(ActorError::new(
        ErrorClass::IllegalArgument,
        format!(
            "invalid ActorSystem name [{name}], must contain only word characters (i.e. [a-zA-Z0-9] plus non-leading '-' or '_')"
        ),
    ))
}

/// A local Classic actor system.
#[derive(Clone)]
pub struct ActorSystem(pub(crate) Arc<SystemInner>);

// ---- the three special references of the provider ----

/// `deadLetters`: every message sent to it (and to dead actors) is published as a `DeadLetter`, or as a `SuppressedDeadLetter`
/// when it is marked `DeadLetterSuppression`. It answers `Watch` as "already dead".
struct DeadLetters {
    path: ActorPath,
    events: Arc<EventStream>,
    me: Weak<DeadLetters>,
}

impl DeadLetters {
    /// `DeadLetterActorRef.specialHandle`: true when `deadLetters` dealt with the message itself, which is then no `DeadLetter`.
    /// A `Watch` is answered with a `DeathWatchNotification` (unless the watchee or the watcher is `deadLetters`), an `Unwatch` is
    /// ignored, an `Identify` is answered with no actor, and a message marked `DeadLetterSuppression` is published as a
    /// `SuppressedDeadLetter` from `sender`.
    fn special_handle(&self, message: &AnyMessage, sender: &ActorRef, me: &ActorRef) -> bool {
        let suppressed = match message.downcast_ref::<SystemMessage>() {
            Some(SystemMessage::Watch { watchee, watcher }) => {
                if watchee != me && watcher != me {
                    watcher.send_system(SystemMessage::DeathWatchNotification {
                        actor: watchee.clone(),
                        existence_confirmed: false,
                        address_terminated: false,
                    });
                }
                return true;
            }
            Some(SystemMessage::Unwatch { .. }) => return true,
            Some(SystemMessage::Terminate | SystemMessage::DeathWatchNotification { .. }) => true,
            Some(_) => false,
            None => {
                if let Some(identify) = message.downcast_ref::<Identify>() {
                    tell_no_such_actor(identify, sender, None);
                    return true;
                }
                self.events.suppresses(message)
            }
        };
        if suppressed {
            self.publish_suppressed(message.clone(), sender.clone(), me.clone());
        }
        suppressed
    }

    fn publish_suppressed(&self, message: AnyMessage, sender: ActorRef, me: ActorRef) {
        let dead = SuppressedDeadLetter {
            message,
            sender,
            recipient: me,
        };
        self.events.publish_suppressed_dead_letter(dead);
    }
}

impl InternalActorRef for DeadLetters {
    fn java_class(&self) -> &'static str {
        "org.apache.pekko.actor.DeadLetterActorRef"
    }

    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, msg: AnyMessage, sender: Option<ActorRef>) {
        let me = ActorRef(self.me.upgrade().expect("alive"));
        if let Some(d) = msg.downcast_ref::<DeadLetter>() {
            // `DeadLetterActorRef.!`: `if (!specialHandle(d.message, d.sender)) eventStream.publish(d)`
            if !self.special_handle(&d.message, &d.sender, &me) {
                self.events.publish_dead_letter(d.clone());
            }
        } else if let (Some(identify), Some(asker)) = (msg.downcast_ref::<Identify>(), &sender) {
            // told to `deadLetters` itself, the reply carries the asker as its sender. Without a sender Pekko throws a
            // NullPointerException (Q-REF-7, open): the message is published like any other, as before.
            tell_no_such_actor(identify, asker, Some(asker.clone()));
        } else {
            let sender = sender.unwrap_or_else(|| me.clone());
            if self.events.suppresses(&msg) {
                self.publish_suppressed(msg, sender, me);
            } else {
                self.events.publish_dead_letter(DeadLetter {
                    message: msg,
                    sender,
                    recipient: me,
                });
            }
        }
    }
    fn send_system(&self, msg: SystemMessage) {
        // `EmptyLocalActorRef.sendSystemMessage`: `specialHandle(message, deadLetters)`; what it does not handle is ignored
        let me = ActorRef(self.me.upgrade().expect("alive"));
        self.special_handle(&(Arc::new(msg) as AnyMessage), &me, &me);
    }
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        true // `EmptyLocalActorRef.isTerminated`
    }
    fn dead_letters_stream(&self) -> Option<&EventStream> {
        Some(&self.events)
    }
}

/// `theOneWhoWalksTheBubblesOfSpaceTime`: the root guardian's supervisor; its death ends the system.
pub(crate) struct BubbleWalker {
    path: ActorPath,
    /// The provider's `terminationPromise`, which `whenTerminated` exposes: it follows `cause_of_termination` only in `stop()`.
    pub(crate) termination: TerminationFuture,
    /// `causeOfTermination`: the walker's own promise. It completes with the cause when a guardian fails, or with `Terminated` in `stop()`;
    /// while it is pending the walker is walking (`isWalking`) and handles messages.
    pub(crate) cause_of_termination: Arc<Promise<Result<Terminated, Failure>>>,
    dispatchers: Vec<Arc<Dispatcher>>,
    /// What runs between `terminationPromise` and `whenTerminated` (a walker made alone, in tests, has none).
    callbacks: OnceLock<Arc<TerminationCallbacks>>,
    /// Where the provider's `log.error` goes (a walker made alone, in tests, logs nowhere).
    events: OnceLock<Arc<EventStream>>,
    pub(crate) root: OnceLock<ActorRef>,
    /// Completes when the walker discards, after it stopped walking, the `DeathWatchNotification` of the root guardian (and of no other actor).
    #[cfg(test)]
    pub(crate) notification_discarded: Arc<Promise<()>>,
}

impl BubbleWalker {
    pub(crate) fn new(
        path: ActorPath,
        termination: TerminationFuture,
        dispatchers: Vec<Arc<Dispatcher>>,
    ) -> Self {
        BubbleWalker {
            path,
            termination,
            cause_of_termination: Promise::new(),
            dispatchers,
            callbacks: OnceLock::new(),
            events: OnceLock::new(),
            root: OnceLock::new(),
            #[cfg(test)]
            notification_discarded: Promise::new(),
        }
    }

    /// `isWalking`.
    fn is_walking(&self) -> bool {
        !self.cause_of_termination.is_completed()
    }

    #[cfg(test)]
    pub(crate) fn dispatchers_are_shut_down(&self) -> bool {
        self.dispatchers.iter().all(|d| d.is_shut_down())
    }

    #[cfg(test)]
    pub(crate) fn shut_down_dispatchers(&self) {
        for d in &self.dispatchers {
            d.shutdown_for_good();
        }
    }
}

impl InternalActorRef for BubbleWalker {
    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, _msg: AnyMessage, _sender: Option<ActorRef>) {}
    fn send_system(&self, msg: SystemMessage) {
        // `sendSystemMessage` only while `isWalking` (`ActorRefProvider.scala:483`)
        if !self.is_walking() {
            #[cfg(test)]
            if matches!(&msg, SystemMessage::DeathWatchNotification { actor, .. } if self.root.get() == Some(actor))
            {
                self.notification_discarded.complete(());
            }
            return;
        }
        match msg {
            SystemMessage::DeathWatchNotification { .. } => self.stop(),
            // `causeOfTermination.tryFailure(ex)` then `child.stop()`: the walker stops walking, so the death of the root is discarded above, `stop()`
            // never runs and the public `terminationPromise` stays pending (the cause is not read by anything else)
            SystemMessage::Failed { child, cause } => {
                if let Some(events) = self.events.get() {
                    let message = format!("guardian {child:?} failed, shutting down!");
                    log_provider_error(events, &cause, message);
                }
                self.cause_of_termination.complete(Err(cause));
                child.stop();
            }
            _ => {}
        }
    }
    fn stop(&self) {
        if let Some(root) = self.root.get() {
            // `causeOfTermination.trySuccess(Terminated(root))` (a no-op once a guardian failed), then
            // `terminationPromise.completeWith(causeOfTermination.future)`: the public future gets whatever the internal one holds, success or failure
            self.cause_of_termination.complete(Ok(Terminated {
                actor: root.clone(),
                existence_confirmed: true,
                address_terminated: true,
            }));
            if let Some(outcome) = self.cause_of_termination.wait(Duration::ZERO) {
                let outcome = outcome.map_err(TerminationError::guardian_failed);
                self.termination.complete(outcome.clone());
                if let Some(callbacks) = self.callbacks.get() {
                    callbacks.provider_terminated(outcome);
                }
            }
        }
        // the default dispatcher runs the termination callbacks: they shut it down when they are done
        let callbacks = self.callbacks.get();
        for d in &self.dispatchers {
            if !callbacks.is_some_and(|c| c.shuts_down(d)) {
                d.shutdown_for_good();
            }
        }
    }
    fn is_terminated(&self) -> bool {
        !self.is_walking()
    }
}

/// `if (system.settings.DebugUnhandledMessage)` of `startDefaultLoggers`.
fn forward_unhandled_as_debug(system_guardian: &Arc<ActorCell>, events: &Arc<EventStream>) {
    let published = events.clone();
    let props = Props::new(move || UnhandledForwarder(published.clone()));
    // a new `/system` has no child of that name
    if let Ok(forwarder) = system_guardian.attach_child(props, Some(UNHANDLED_FORWARDER_NAME), true)
    {
        events.subscribe(&forwarder, Channel::UnhandledMessage);
    }
}

// ---- guardian actors ----

/// `log.error(cause, message)` of the provider (`Logging.withMarker(eventStream, classOf[LocalActorRefProvider])`).
fn log_provider_error(events: &EventStream, cause: &Failure, message: String) {
    events.publish_error(ErrorEvent {
        cause: Some(cause.clone()),
        log_source: "LocalActorRefProvider".to_owned(),
        log_class: "org.apache.pekko.actor.LocalActorRefProvider".to_owned(),
        message: Some(message),
        activity: Activity::Other,
    });
}

/// `rootGuardianStrategy`: whatever fails `/user` or `/system` is logged and stops it, which ends the system.
fn root_guardian_strategy(events: Arc<EventStream>) -> SupervisorStrategy {
    OneForOneStrategy::new(-1, move |cause| {
        let message = "guardian failed, shutting down system".to_owned();
        log_provider_error(&events, cause, message);
        Directive::Stop
    })
    .into()
}

/// `LocalActorRefProvider.Guardian` (root and `/user`).
struct Guardian {
    strategy: SupervisorStrategy,
}

impl Actor for Guardian {
    fn required_message_queue() -> Option<MessageQueueSemantics> {
        Some(MessageQueueSemantics::UNBOUNDED)
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.strategy.clone()
    }
    /// "guardian MUST NOT lose its children during restart".
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<Terminated>() {
            let me = ctx.self_ref();
            ctx.stop(&me);
            Ok(Handled::Yes)
        } else if let Some(stop) = msg.downcast_ref::<StopChild>() {
            ctx.stop(&stop.0);
            Ok(Handled::Yes)
        } else {
            Ok(Handled::No)
        }
    }
}

/// `LocalActorRefProvider.SystemGuardian`. Termination hooks are not supported yet.
struct SystemGuardian {
    guardian: ActorRef,
}

impl Actor for SystemGuardian {
    fn required_message_queue() -> Option<MessageQueueSemantics> {
        Some(MessageQueueSemantics::UNBOUNDED)
    }
    /// "guardian MUST NOT lose its children during restart". Its strategy is the default one (`systemGuardianStrategy`).
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(t) = msg.downcast_ref::<Terminated>() {
            if t.actor == self.guardian {
                // no termination hooks registered: time for the system guardian to stop
                let me = ctx.self_ref();
                ctx.stop(&me);
            }
            Ok(Handled::Yes)
        } else if let Some(stop) = msg.downcast_ref::<StopChild>() {
            ctx.stop(&stop.0);
            Ok(Handled::Yes)
        } else {
            Ok(Handled::No)
        }
    }
}

impl ActorSystem {
    /// A system with the runtime settings given directly: no configuration is read, unlike
    /// [`create`](Self::create) and [`create_from_config`](Self::create_from_config).
    pub fn create_with_settings(name: &str, settings: Settings) -> Result<ActorSystem, ActorError> {
        Self::create_with_clock(name, settings, Arc::new(NanoClock))
    }

    /// Like [`ActorSystem::create_with_settings`] with the clock injected: it measures the throughput deadline and drives the scheduler.
    pub(crate) fn create_with_clock(
        name: &str,
        settings: Settings,
        clock: Arc<dyn Clock>,
    ) -> Result<ActorSystem, ActorError> {
        Self::create_with(name, settings, clock, Arc::new(ParkWaiter), None)
    }

    /// Like [`ActorSystem::create_with_clock`] with the executor of the default dispatcher replaced (the internal dispatcher
    /// that runs the guardians keeps its pool): the seam that lets tests make the executor reject tasks.
    #[cfg(test)]
    pub(crate) fn create_with_executor(
        name: &str,
        settings: Settings,
        clock: Arc<dyn Clock>,
        executor: Arc<dyn Executor>,
    ) -> Result<ActorSystem, ActorError> {
        Self::create_with(name, settings, clock, Arc::new(ParkWaiter), Some(executor))
    }

    /// Like [`ActorSystem::create_with_clock`] with the `Waiter` of the scheduler injected too, so that tests move all the time.
    #[cfg(test)]
    pub(crate) fn create_with_time(
        name: &str,
        settings: Settings,
        clock: Arc<dyn Clock>,
        waiter: Arc<dyn Waiter>,
    ) -> Result<ActorSystem, ActorError> {
        Self::create_with(name, settings, clock, waiter, None)
    }

    fn create_with(
        name: &str,
        settings: Settings,
        clock: Arc<dyn Clock>,
        waiter: Arc<dyn Waiter>,
        executor: Option<Arc<dyn Executor>>,
    ) -> Result<ActorSystem, ActorError> {
        check_name(name)?;
        // `guardianSupervisorStrategyConfigurator.create()`: before any thread starts, so that a failure leaves none behind
        let strategy_name = &settings.guardian_supervisor_strategy;
        let Some(guardian_strategy) = settings.supervisor_strategies.create(strategy_name) else {
            return Err(ActorError::new(ErrorClass::Configuration, strategy_name));
        };
        let root_path = ActorPath::root(Address::local("pekko", name));
        let turn_policy = TurnPolicy::new(settings.throughput, settings.throughput_deadline_time);
        let dispatcher = match executor {
            Some(executor) => Dispatcher::with_executor(executor, turn_policy, clock.clone()),
            None => Dispatcher::start_with(name, settings.parallelism, turn_policy, clock.clone())
                .map_err(|e| no_threads(DEFAULT_DISPATCHER_ID, &e))?,
        };
        let events = EventStream::new();
        let internal = format!("{name}-internal");
        let internal_dispatcher = Dispatcher::start_with(&internal, 4, turn_policy, clock.clone())
            .map_err(|e| no_threads("pekko.actor.internal-dispatcher", &e))?;
        let hooks = TimerHooks {
            tick_nanos: i64::try_from(settings.scheduler_tick_duration.as_nanos())
                .unwrap_or(i64::MAX),
            ticks_per_wheel: settings.scheduler_ticks_per_wheel,
            shutdown_timeout: settings.scheduler_shutdown_timeout,
            ..TimerHooks::new(clock, waiter)
        };
        let scheduler = Scheduler::start(name, dispatcher.clone(), events.clone(), hooks);
        let scheduler = Arc::new(scheduler);
        let termination =
            TerminationCallbacks::new(dispatcher.clone(), scheduler.clone(), events.clone());
        let dead_letters = ActorRef(Arc::new_cyclic(|me| DeadLetters {
            path: root_path.new_child("deadLetters", 0),
            events: events.clone(),
            me: me.clone(),
        }));
        let sys = Arc::new(SystemInner {
            name: name.to_string(),
            settings,
            events,
            dispatcher: dispatcher.clone(),
            scheduler: scheduler.clone(),
            root_path: root_path.clone(),
            root_guardian: OnceLock::new(),
            guardian: OnceLock::new(),
            system_guardian: OnceLock::new(),
            dead_letter_mailbox: DeadLetterMailbox::new(dead_letters.clone()),
            dead_letters,
            termination: termination.clone(),
            terminating: AtomicBool::new(false),
            config_settings: OnceLock::new(),
            dispatchers: Dispatchers::default(),
            #[cfg(test)]
            walker: OnceLock::new(),
        });

        // `defaultMailbox = mailboxes.lookup(DefaultMailboxId)`: the guardians take it directly, not through `getMailboxType`
        let default_mailbox = sys
            .settings
            .mailboxes
            .lookup(Mailboxes::DEFAULT_MAILBOX_ID)
            .unwrap_or_else(|_| Arc::new(UnboundedMailbox));
        // rootGuardian, supervised by the bubble walker
        let bubble = Arc::new(BubbleWalker::new(
            root_path.new_child("bubble-walker", 0),
            Promise::new(),
            vec![dispatcher, internal_dispatcher.clone()],
        ));
        bubble.callbacks.set(termination).ok();
        bubble.events.set(sys.events.clone()).ok();
        #[cfg(test)]
        sys.walker.set(bubble.clone()).ok();
        let walker = ActorRef(bubble.clone());
        let root_events = sys.events.clone();
        // a guardian whose default mailbox cannot be made: `ActorSystem.create` fails, and stops the threads it started, because there is
        // no system to terminate
        let threads = [sys.dispatcher.clone(), internal_dispatcher.clone()];
        let no_mailbox = |cause: Failure| {
            // nothing is scheduled yet; all that can fail is a timer that does not stop in time, and the creation fails already
            let _ = scheduler.close();
            threads.iter().for_each(|pool| pool.shutdown_for_good());
            let problem = "the mailbox of a guardian could not be created".to_owned();
            ConfigurationError::caused_by(problem, cause.to_string())
        };
        let root = ActorCell::new_local(
            &sys,
            internal_dispatcher.clone(),
            Props::new(move || Guardian {
                strategy: root_guardian_strategy(root_events.clone()),
            })
            .with_resolved_mailbox(default_mailbox.clone()),
            walker,
            root_path.clone(),
        )
        .map_err(no_mailbox)?;
        bubble.root.set(root.self_ref()).ok();
        sys.root_guardian.set(root.clone()).ok();

        // /user and /system are children of the root guardian that bypass actorOf (reserveChild + initChild)
        let make_guardian = |name: &str, props: Props| {
            root.reserve_child(name);
            let cell = ActorCell::new_local(
                &sys,
                internal_dispatcher.clone(),
                props,
                root.self_ref(),
                root_path.new_child(name, 0),
            )
            .map_err(no_mailbox)?;
            root.init_child(name, cell.self_ref());
            Ok::<_, ConfigurationError>(cell)
        };
        // `guardianStrategy`: only `/user` takes it; `/system` keeps the default one
        let user = make_guardian(
            "user",
            Props::new(move || Guardian {
                strategy: guardian_strategy.clone(),
            })
            .with_resolved_mailbox(default_mailbox.clone()),
        )?;
        sys.guardian.set(user.clone()).ok();
        let user_ref = user.self_ref();
        let system_guardian = make_guardian(
            "system",
            Props::new(move || SystemGuardian {
                guardian: user_ref.clone(),
            })
            .with_resolved_mailbox(default_mailbox.clone()),
        )?;
        sys.system_guardian.set(system_guardian.clone()).ok();

        // provider.init: start the root, then chain death watchers so that killing the guardian stops everything
        // the guardians are attached synchronously by the provider; their behaviour is unchanged (no evidence yet)
        let _ = root.start();
        let _ = user.start();
        let _ = system_guardian.start();
        let (sg, ug, rg) = (system_guardian.self_ref(), user.self_ref(), root.self_ref());
        sg.send_system(SystemMessage::Watch {
            watchee: ug,
            watcher: sg.clone(),
        });
        rg.send_system(SystemMessage::Watch {
            watchee: sg,
            watcher: rg.clone(),
        });
        if sys.settings.debug_unhandled {
            forward_unhandled_as_debug(&system_guardian, &sys.events);
        }
        Ok(ActorSystem(sys))
    }

    /// `ActorSystem.name`.
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// `provider.rootPath`.
    pub fn root_path(&self) -> &ActorPath {
        &self.0.root_path
    }

    /// The `/user` guardian.
    pub fn guardian(&self) -> ActorRef {
        self.0.guardian.get().expect("initialised").self_ref()
    }

    /// The `/system` guardian.
    pub fn system_guardian(&self) -> ActorRef {
        self.0
            .system_guardian
            .get()
            .expect("initialised")
            .self_ref()
    }

    /// `system.actorSelection(path)`: a relative path starts at the root guardian. A path `java.net.URI` answers with a
    /// `NumberFormatException` (an out-of-range IPv4 octet embedded in an IPv6 literal) is an error, not a selection.
    pub fn actor_selection(
        &self,
        path: &str,
    ) -> Result<ActorSelection, crate::actor::NumberFormatError> {
        ActorSelection::new(&self.0, &self.0.root_guardian(), path)
    }

    pub fn dead_letters(&self) -> ActorRef {
        self.0.dead_letters.clone()
    }

    /// `system.eventStream`.
    pub fn event_stream(&self) -> &EventStream {
        &self.0.events
    }

    pub fn settings(&self) -> &Settings {
        &self.0.settings
    }

    /// `system.scheduler`.
    pub fn scheduler(&self) -> &Scheduler {
        &self.0.scheduler
    }

    /// `system.actorOf(props)`: a top-level actor with a generated name (`$a`, `$b`, ...).
    pub fn actor_of(&self, props: Props) -> Result<ActorRef, ActorError> {
        self.0
            .guardian
            .get()
            .expect("initialised")
            .attach_child(props, None, true)
    }

    /// `system.actorOf(props, name)`.
    ///
    /// Pekko refuses a `null` name with `InvalidActorNameException("actor name must not be null")`. Here an absent name
    /// cannot be written (Q-REF-14), where a name can:
    ///
    /// ```no_run
    /// # use rakka_actor::actor::{props::Props, system::ActorSystem};
    /// # fn create(system: &ActorSystem, props: Props) {
    /// let _ = system.actor_of_named(props, "kid");
    /// # }
    /// ```
    ///
    /// ```compile_fail,E0308
    /// # use rakka_actor::actor::{props::Props, system::ActorSystem};
    /// # fn create(system: &ActorSystem, props: Props) {
    /// let _ = system.actor_of_named(props, None::<&str>);
    /// # }
    /// ```
    pub fn actor_of_named(&self, props: Props, name: &str) -> Result<ActorRef, ActorError> {
        self.0
            .guardian
            .get()
            .expect("initialised")
            .attach_child(props, Some(name), true)
    }

    /// `systemActorOf(props, name)`: an actor of a library or of the toolkit, under `/system`, which stops only once every
    /// actor under `/user` did. It is made as [`actor_of_named`](Self::actor_of_named) makes one, deployment included.
    pub fn system_actor_of(&self, props: Props, name: &str) -> Result<ActorRef, ActorError> {
        self.0
            .system_guardian
            .get()
            .expect("initialised")
            .attach_child(props, Some(name), true)
    }

    /// `system.stop(actor)`: top-level actors are stopped by their guardian, others directly.
    pub fn stop(&self, actor: &ActorRef) {
        let parent = actor.path().parent();
        let guardian = self.guardian();
        let sys_guardian = self.system_guardian();
        if parent == *guardian.path() {
            guardian.tell_any(Arc::new(StopChild(actor.clone())), None);
        } else if parent == *sys_guardian.path() {
            sys_guardian.tell_any(Arc::new(StopChild(actor.clone())), None);
        } else {
            actor.stop();
        }
    }

    /// `system.terminate()`.
    pub fn terminate(&self) -> TerminationFuture {
        self.0.terminating.store(true, Ordering::SeqCst);
        // finalTerminate: stop the /user guardian; the rest follows through death watch
        self.0
            .guardian
            .get()
            .expect("initialised")
            .self_ref()
            .stop();
        self.when_terminated()
    }

    /// `system.whenTerminated`: completes once the system terminated and every callback of
    /// [`register_on_termination`](Self::register_on_termination) ran.
    pub fn when_terminated(&self) -> TerminationFuture {
        self.0.termination.done()
    }

    /// `system.registerOnTermination`: `callback` runs, on the default dispatcher, once every actor stopped and before
    /// [`when_terminated`](Self::when_terminated) completes. Callbacks run one at a time, the last registered first; one
    /// that panics is reported and the rest still run.
    ///
    /// Once the system terminated, so also from a callback, this is [`AlreadyTerminated`].
    pub fn register_on_termination(
        &self,
        callback: impl FnOnce() + Send + 'static,
    ) -> Result<(), AlreadyTerminated> {
        self.0.termination.add(Box::new(callback))
    }
}

impl std::fmt::Display for ActorSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.root_path.address())
    }
}

#[allow(dead_code)]
fn _assert_send_sync() {
    fn is<T: Send + Sync>() {}
    is::<ActorSystem>();
    let _ = LocalActorRef::is_terminated;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Noop;
    impl Actor for Noop {}

    const WAIT: Duration = Duration::from_secs(10);

    #[test]
    fn invalid_system_names_are_rejected() {
        for bad in ["", "-a", "_a", "a b", "a.b", "é"] {
            let e = ActorSystem::create(bad).err().expect(bad);
            assert_eq!(e.simple_class_name(), "IllegalArgumentException");
        }
        assert!(ActorSystem::create("Sys-1_x").is_ok());
    }

    #[test]
    fn spawn_names_and_duplicates() {
        let sys = ActorSystem::create("t1").unwrap();
        let a = sys.actor_of_named(Props::new(|| Noop), "a").unwrap();
        assert_eq!(a.path().to_string(), "pekko://t1/user/a");
        assert_eq!(
            sys.actor_of(Props::new(|| Noop)).unwrap().path().name(),
            "$a"
        );
        let dup = sys.actor_of_named(Props::new(|| Noop), "a").unwrap_err();
        assert_eq!(dup.class(), ErrorClass::InvalidActorName);
        sys.terminate()
            .wait(WAIT)
            .expect("ended")
            .expect("terminated normally");
    }

    #[test]
    fn stop_and_terminate_complete_the_chain() {
        let sys = ActorSystem::create("t2").unwrap();
        let a = sys.actor_of_named(Props::new(|| Noop), "a").unwrap();
        sys.stop(&a);
        let end = std::time::Instant::now() + WAIT;
        while !a.is_terminated() && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(a.is_terminated());
        let t = sys
            .terminate()
            .wait(WAIT)
            .expect("ended")
            .expect("terminated normally");
        assert!(t.existence_confirmed && t.address_terminated);
        let late = sys.actor_of_named(Props::new(|| Noop), "late").unwrap_err();
        assert_eq!(late.class(), ErrorClass::IllegalState);
    }

    #[test]
    fn terminating_an_empty_system_closes_the_guardian_to_new_children() {
        // regression: `setTerminated()` must run when there are no children to wait for
        let sys = ActorSystem::create("t3").unwrap();
        sys.terminate()
            .wait(WAIT)
            .expect("ended")
            .expect("terminated normally");
        assert_eq!(
            sys.actor_of(Props::new(|| Noop)).unwrap_err().class(),
            ErrorClass::IllegalState
        );
    }
}
