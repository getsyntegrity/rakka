// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventStream.scala, actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala and actor/src/main/scala/org/apache/pekko/actor/Actor.scala (Apache-2.0).
//! The event stream (`EventStream`), reduced to the channels the Classic runtime publishes on: dead letters (suppressed or
//! not), unhandled messages, errors, warnings and debug events.
//! The generic bus contract is [`EventBus`].

mod bus;
pub use bus::{
    EventBus, LookupBus, LookupClassification, ScanningBus, ScanningClassification,
    compare_actor_subscribers,
};

mod logging;
mod marker;
pub(crate) mod unhandled_forwarder;

pub use logging::{LogLevel, LoggingAdapter, UnsupportedLogLevel, format_log_template};
pub use marker::{LogMarker, MarkerLoggingAdapter, actor_log_marker_dead_letter};

use std::any::{Any, TypeId};
use std::cell::Cell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, RwLock};

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::drop_guarded;
use crate::actor::failure::Failure;
use crate::actor::props::{AnyMessage, PoisonPill};
use crate::actor::supervision::Directive;
use crate::dispatch::sysmsg::Terminated;

/// `org.apache.pekko.actor.DeadLetter`
#[derive(Clone)]
pub struct DeadLetter {
    /// The undeliverable message.
    pub message: AnyMessage,
    /// Who sent it (`deadLetters` when nobody did).
    pub sender: ActorRef,
    /// The actor it was addressed to.
    pub recipient: ActorRef,
}

/// `org.apache.pekko.actor.SuppressedDeadLetter`: the dead letter of a message Pekko marks `DeadLetterSuppression`, for which
/// ending up as one is expected and harmless. It is published instead of a [`DeadLetter`], not in addition to it.
///
/// The marked messages are `PoisonPill`, `Terminated`, the system messages that stop an actor or tell a watcher that one died
/// (their type is private) and the types declared with [`EventStream::suppress_dead_letters_of`].
#[derive(Clone)]
pub struct SuppressedDeadLetter {
    /// The undeliverable message.
    pub message: AnyMessage,
    /// Who sent it (`deadLetters` when nobody did).
    pub sender: ActorRef,
    /// Always `deadLetters`, which published it; the actor it was addressed to is not kept.
    pub recipient: ActorRef,
}

/// `org.apache.pekko.actor.UnhandledMessage`; as in Pekko it is one of the `AllDeadLetters`.
#[derive(Clone)]
pub struct UnhandledMessage {
    /// The message the actor did not handle.
    pub message: AnyMessage,
    /// Who sent it.
    pub sender: ActorRef,
    /// The actor that left it unhandled.
    pub recipient: ActorRef,
}

/// `org.apache.pekko.actor.Dropped`: a message discarded on purpose (a full queue, a router without routees); one of the
/// `AllDeadLetters`. Whoever discards it publishes it ([`EventStream::publish_dropped`]) or tells it to a reference; told
/// to `deadLetters` it is published as a [`DeadLetter`] that carries it.
#[derive(Clone)]
pub struct Dropped {
    /// The discarded message.
    pub message: AnyMessage,
    /// Why it was discarded.
    pub reason: String,
    /// Who sent it; `None` is Pekko's `ActorRef.noSender`.
    pub sender: Option<ActorRef>,
    /// The actor it was addressed to, `None` where Pekko names `ActorRef.noSender`.
    pub recipient: Option<ActorRef>,
}

/// What the reporter of an event was doing, with the failures involved. The sentence of the event names none of them: whoever wants one
/// in a text writes it from here.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Activity {
    /// Nothing more than the sentence of the event says.
    Other,
    /// A supervisor applied its decision to the child that failed with the cause.
    Supervising,
    /// `pre_restart` failed; the restart goes on.
    PreRestart,
    /// `post_stop` failed; the termination goes on.
    PostStop,
    /// An `ExecutionContext` ran a task, which failed.
    RunningTask,
    /// A message was being sent; the sender is not told.
    Sending,
    /// The handling of `failure` failed with the cause, so the actor stops without asking its supervisor.
    EmergencyStop { failure: Failure },
    /// The instance failed while it restarted, so it cannot go on: a resume restarts it.
    ResumeIntoRestart { failure: Failure },
    /// There is no instance to which `directive` could apply, so the actor is created again. `failure` is what the supervisor
    /// decided about, if it did.
    IntoCreate {
        directive: Directive,
        failure: Option<Failure>,
    },
}

/// `org.apache.pekko.event.Logging.Error`: an error the runtime reports on the event stream.
#[derive(Debug, Clone)]
pub struct ErrorEvent {
    /// The failure the event is about; `None` is `Logging.Error.NoCause`.
    pub cause: Option<Failure>,
    /// `logSource`: the path of the actor or the class name of the component that reports it.
    pub log_source: String,
    /// `logClass`: the class of the reporter.
    pub log_class: String,
    /// The text of the event; `None` is Pekko's `null`, the `getMessage` of an exception that has none.
    pub message: Option<String>,
    /// What the reporter was doing.
    pub activity: Activity,
}

/// `org.apache.pekko.event.Logging.Warning`: a warning the runtime reports on the event stream.
#[derive(Debug, Clone)]
pub struct WarningEvent {
    /// `logSource`: the path of the actor that reports it.
    pub log_source: String,
    /// `logClass`: the class of the reporter.
    pub log_class: String,
    /// The text of the event; `None` is Pekko's `null`.
    pub message: Option<String>,
    /// The failure the warning is about, if it is about one.
    pub cause: Option<Failure>,
}

/// `org.apache.pekko.event.Logging.Debug`: what the runtime reports on the event stream when a `pekko.actor.debug` flag asks
/// for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugEvent {
    /// `logSource`: the path of the actor that reports it.
    pub log_source: String,
    /// `logClass`: the class of the reporter.
    pub log_class: String,
    /// The text of the event.
    pub message: String,
}

/// The event classes a subscriber can ask for. More are added as the runtime publishes more of Pekko's events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Channel {
    /// Subscribes to [`DeadLetter`] events.
    DeadLetter,
    /// Subscribes to [`SuppressedDeadLetter`] events.
    SuppressedDeadLetter,
    /// Subscribes to `AllDeadLetters`: [`DeadLetter`], [`SuppressedDeadLetter`], [`UnhandledMessage`] and [`Dropped`] events.
    AllDeadLetters,
    /// Subscribes to [`UnhandledMessage`] events.
    UnhandledMessage,
    /// Subscribes to [`Dropped`] events.
    Dropped,
    /// Subscribes to [`ErrorEvent`] events.
    Error,
    /// Subscribes to [`WarningEvent`] events.
    Warning,
    /// Subscribes to [`DebugEvent`] events.
    Debug,
}

/// `system.eventStream`.
#[derive(Default)]
pub struct EventStream {
    subscribers: Mutex<Vec<(Channel, ActorRef)>>,
    /// The user's message types that extend `DeadLetterSuppression`.
    suppressed_types: RwLock<HashSet<TypeId>>,
}

impl EventStream {
    pub(crate) fn new() -> Arc<EventStream> {
        Arc::new(EventStream::default())
    }

    /// `eventStream.subscribe(subscriber, channel)`.
    pub fn subscribe(&self, subscriber: &ActorRef, channel: Channel) {
        let mut subs = self.subscribers.lock().unwrap();
        if !subs.iter().any(|(c, s)| *c == channel && s == subscriber) {
            subs.push((channel, subscriber.clone()));
        }
    }

    /// Declares that messages of type `M` extend `DeadLetterSuppression`: from now on, one that this system cannot deliver is
    /// published as a [`SuppressedDeadLetter`] and no [`DeadLetter`]. The declaration cannot be undone.
    ///
    /// Pekko marks the class itself; a message here is type-erased, so each system is told the types.
    ///
    /// `M` is meant to be a message of the user. Do not declare [`SuppressedDeadLetter`]: Pekko's does not extend
    /// `DeadLetterSuppression`, the call is not rejected (Q-EVT-9 is open), and a `deadLetters` subscribed to the
    /// [`Channel::SuppressedDeadLetter`] channel of its own system would then publish without end.
    pub fn suppress_dead_letters_of<M: Any>(&self) {
        self.suppressed_types
            .write()
            .unwrap()
            .insert(TypeId::of::<M>());
    }

    /// Whether `message` is a `DeadLetterSuppression`, system messages aside.
    pub(crate) fn suppresses(&self, message: &AnyMessage) -> bool {
        message.is::<PoisonPill>()
            || message.is::<Terminated>()
            || self
                .suppressed_types
                .read()
                .unwrap()
                .contains(&(**message).type_id())
    }

    /// `eventStream.unsubscribe(subscriber)`.
    pub fn unsubscribe(&self, subscriber: &ActorRef) {
        let released: Vec<_> = self
            .subscribers
            .lock()
            .unwrap()
            .extract_if(.., |(_, s)| s == subscriber)
            .collect();
        // an entry can be the last reference to a cell: its `Drop` runs unlocked and its panic stops here (Q-EVT-15)
        released.into_iter().for_each(drop_guarded);
    }

    /// Hands `event` to the subscribers of any of `channels`, once each.
    fn deliver(&self, channels: &[Channel], event: AnyMessage) {
        let (released, targets) = {
            let mut subs = self.subscribers.lock().unwrap();
            // dead subscribers are dropped (Pekko unsubscribes terminated subscribers), but not `deadLetters`
            // never waits for a hand-over: it can publish, and would then wait for this lock
            let released: Vec<_> = subs
                .extract_if(.., |(_, s)| {
                    s.0.is_terminated_without_waiting() && s.0.dead_letters_stream().is_none()
                })
                .collect();
            let mut targets: Vec<ActorRef> = Vec::new();
            for (_, s) in subs.iter().filter(|(c, _)| channels.contains(c)) {
                // the `deadLetters` of this stream would publish a dead letter here again, without end (Q-REF-12)
                let own_dead_letters =
                    s.0.dead_letters_stream()
                        .is_some_and(|own| std::ptr::eq(own, self));
                if !(own_dead_letters && event.is::<DeadLetter>()) && !targets.contains(s) {
                    targets.push(s.clone());
                }
            }
            (released, targets)
        };
        released.into_iter().for_each(drop_guarded); // unlocked, as in `unsubscribe`
        for t in targets {
            t.tell_any(event.clone(), None);
        }
    }

    pub(crate) fn publish_dead_letter(&self, d: DeadLetter) {
        let channels = [Channel::DeadLetter, Channel::AllDeadLetters];
        self.deliver(&channels, Arc::new(d));
    }

    pub(crate) fn publish_suppressed_dead_letter(&self, d: SuppressedDeadLetter) {
        let channels = [Channel::SuppressedDeadLetter, Channel::AllDeadLetters];
        self.deliver(&channels, Arc::new(d));
    }

    /// `eventStream.publish(Dropped(..))`: whatever discards a message on purpose reports it here.
    pub fn publish_dropped(&self, d: Dropped) {
        let channels = [Channel::Dropped, Channel::AllDeadLetters];
        self.deliver(&channels, Arc::new(d));
    }

    /// `eventStream.publish(UnhandledMessage(..))`, which `unhandled` calls.
    pub fn publish_unhandled(&self, u: UnhandledMessage) {
        let channels = [Channel::UnhandledMessage, Channel::AllDeadLetters];
        self.deliver(&channels, Arc::new(u));
    }

    pub(crate) fn publish_error(&self, e: ErrorEvent) {
        self.deliver(&[Channel::Error], Arc::new(e));
    }

    pub(crate) fn publish_warning(&self, w: WarningEvent) {
        self.deliver(&[Channel::Warning], Arc::new(w));
    }

    pub(crate) fn publish_debug(&self, d: DebugEvent) {
        self.deliver(&[Channel::Debug], Arc::new(d));
    }
}

thread_local! {
    /// The threads that are publishing a dispatch failure right now (`DispatchFailureReporting.reporting`).
    static REPORTING: Cell<bool> = const { Cell::new(false) };
}

/// `DispatchFailureReporting.report` (`AbstractDispatcher.scala:91-103`): publishing an error tells its subscribers, which can
/// fail to be scheduled and report again from inside the publication. A report made while this thread is already publishing one
/// goes to the standard output (`StandardOutLogger`) instead of the event stream, so it cannot recurse.
pub(crate) fn report_dispatch_failure(events: &EventStream, event: ErrorEvent) {
    if REPORTING.replace(true) {
        println!(
            "[ERROR] [{}] {} ({})",
            event.log_source,
            event.message.as_deref().unwrap_or("null"),
            event
                .cause
                .map_or_else(String::new, |cause| cause.to_string())
        );
        return;
    }
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            REPORTING.set(false); // the `finally { reporting.remove(thread) }`
        }
    }
    let _done = Done;
    // `publish` swallows what a subscriber throws (NonFatal): a failing report must not stop the reporter
    let _ = catch_unwind(AssertUnwindSafe(|| events.publish_error(event)));
}
