// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala, actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala, actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala, actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala and actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! What Pekko would show of a failure: its class, its message and its causes, written from the public values of a [`Failure`]. Only the
//! oracle harness and the tests that compare with Pekko use it: the runtime does not know it (Q-X-64). It reads, and never decides.

use std::fmt;

use rakka_actor::actor::failure::{
    Failure, FailureKind, InitializationPhase, MessageType, RuntimeError,
};
use rakka_actor::actor::fault::Throwable;
use rakka_actor::actor::props::{ActorIdentity, Kill, ReceiveTimeout};
use rakka_actor::actor::supervision::Directive;
use rakka_actor::actor::{ActorRef, UnbecomeError, WatchError, WrongActorType};
use rakka_actor::dispatch::{Failed, Terminated};
use rakka_actor::event::{Activity, ErrorEvent, WarningEvent};

const INITIALIZATION: &str = "org.apache.pekko.actor.ActorInitializationException";
const PRE_RESTART: &str = "org.apache.pekko.actor.PreRestartException";
const POST_RESTART: &str = "org.apache.pekko.actor.PostRestartException";
const NO_STACK_TRACE: &str = "scala.util.control.NoStackTrace";
/// What Pekko 2.0.0 on JDK 17 says when a constructor reads `actor.receive` before there is an actor.
const NO_RECEIVE_YET: &str = "Cannot invoke \"org.apache.pekko.actor.Actor.receive()\" because the return value of \
                              \"org.apache.pekko.actor.ActorCell.actor()\" is null";
const INTERRUPTED: &str = "java.lang.InterruptedException";

/// A failure as the exception Pekko would have.
#[derive(Clone, PartialEq)]
pub struct Jvm {
    /// Its class, declared superclasses and message.
    own: Throwable,
    cause: Option<Box<Jvm>>,
    dead: Option<ActorRef>,
    actor: Option<ActorRef>,
    original_cause: Option<Box<Jvm>>,
}

impl Jvm {
    pub fn of(failure: &Failure) -> Jvm {
        match failure.kind() {
            FailureKind::Killed => {
                Jvm::new("org.apache.pekko.actor.ActorKilledException", Some("Kill"))
            }
            FailureKind::Panic { message } => {
                Jvm::new("java.lang.RuntimeException", message.as_deref())
            }
            FailureKind::DeathPact { dead } => {
                let text = format!("Monitored actor [{dead:?}] terminated");
                let mut pact = Jvm::new("org.apache.pekko.actor.DeathPactException", Some(&text));
                pact.dead = Some(dead.clone());
                pact
            }
            FailureKind::Initialization {
                actor,
                phase,
                cause,
            } => Jvm::of_initialization(actor, phase, cause),
            _ => Jvm::of_user_error(failure),
        }
    }

    fn new(class: &str, message: Option<&str>) -> Jvm {
        Jvm::from(&Throwable::new(class, message))
    }

    fn of_user_error(failure: &Failure) -> Jvm {
        if let Some(thrown) = failure.downcast_ref::<Throwable>() {
            return Jvm::from(thrown);
        }
        let assertion = |text: &str| {
            let error = Throwable::new("java.lang.AssertionError", Some(text));
            Jvm::from(&error.with_superclasses(["java.lang.Error"]))
        };
        if let Some(wrong) = failure.downcast_ref::<WrongActorType>() {
            let (actor, wanted) = (wrong.actor, wrong.wanted);
            let text = format!("class {actor} cannot be cast to class {wanted}");
            return Jvm::new("java.lang.ClassCastException", Some(&text));
        }
        if failure.downcast_ref::<UnbecomeError>().is_some() {
            return Jvm::new("java.lang.NullPointerException", Some(NO_RECEIVE_YET));
        }
        if let Some(refused) = failure.downcast_ref::<WatchError>() {
            return Jvm::of_watch(refused);
        }
        match failure.downcast_ref::<RuntimeError>() {
            Some(RuntimeError::Terminated) => Jvm::new(
                "org.apache.pekko.actor.IllegalActorStateException",
                Some("This Actor has been terminated"),
            ),
            Some(RuntimeError::RestartNotSuspended { status }) => assertion(&format!(
                "assertion failed: mailbox must be suspended during restart, status={status}"
            )),
            Some(RuntimeError::CreationForAnotherFailure) => assertion("assertion failed"),
            Some(RuntimeError::MissingBehavior) => {
                let class = "java.util.NoSuchElementException";
                let empty = Throwable::new(class, Some("head of empty list"));
                Jvm::from(&empty.with_superclasses(["java.lang.RuntimeException"]))
            }
            _ => Jvm::new("java.lang.Exception", Some(&failure.to_string())),
        }
    }

    /// The exception of a refused `watch` or `watchWith`.
    pub fn of_watch(refused: &WatchError) -> Jvm {
        Jvm::new(
            "java.lang.IllegalStateException",
            Some(&refused.to_string()),
        )
    }

    fn of_initialization(actor: &ActorRef, phase: &InitializationPhase, cause: &Failure) -> Jvm {
        let path = actor.path();
        let (class, text, original, cause) = match phase {
            InitializationPhase::PreRestart { original, message } => {
                let (original, message) = (Jvm::of(original), message_class(*message));
                let class = original.class();
                let text = format!("{path}: exception in preRestart(class {class}, {message})");
                (PRE_RESTART, text, Some(original), Some(Jvm::of(cause)))
            }
            InitializationPhase::PostRestart { original } => {
                let original = Jvm::of(original);
                let text = format!(
                    "{path}: exception post restart (class {})",
                    original.class()
                );
                (POST_RESTART, text, Some(original), Some(Jvm::of(cause)))
            }
            _ => match cause.downcast_ref::<RuntimeError>() {
                Some(RuntimeError::MailboxRequirement { required, got }) => {
                    let text = format!(
                        "{path}: Actor [{actor:?}] requires mailbox type [{required}] got [{got}]"
                    );
                    (INITIALIZATION, text, None, None)
                }
                Some(RuntimeError::CellNotMade(cause)) => {
                    let text = format!("{path}: failure while creating ActorCell");
                    (INITIALIZATION, text, None, Some(Jvm::of(cause)))
                }
                _ => {
                    let cause = Jvm::of(cause);
                    let text = if cause.is_a(INTERRUPTED) {
                        format!("{path}: interruption during creation")
                    } else {
                        let root = cause.root().message().unwrap_or("No message available");
                        format!("{path}: exception during creation, root cause message: [{root}]")
                    };
                    (INITIALIZATION, text, None, Some(cause))
                }
            },
        };
        let mut failed = Jvm::new(class, Some(&text));
        failed.actor = Some(actor.clone());
        failed.original_cause = original.map(Box::new);
        failed.cause = cause.map(Box::new);
        failed
    }

    /// `getClass.getName`.
    pub fn class(&self) -> &str {
        self.own.class()
    }

    /// `getMessage`.
    pub fn message(&self) -> Option<&str> {
        self.own.message()
    }

    /// `getCause`.
    pub fn cause(&self) -> Option<&Jvm> {
        self.cause.as_deref()
    }

    /// `isInstanceOf`.
    pub fn is_a(&self, class: &str) -> bool {
        self.own.is_a(class)
    }

    /// `DeathPactException.dead`.
    pub fn dead(&self) -> Option<&ActorRef> {
        self.dead.as_ref()
    }

    /// `ActorInitializationException.getActor`.
    pub fn actor(&self) -> Option<&ActorRef> {
        self.actor.as_ref()
    }

    /// `originalCause` of `PreRestartException` and `PostRestartException`.
    pub fn original_cause(&self) -> Option<&Jvm> {
        self.original_cause.as_deref()
    }

    /// `OriginalRestartException.unapply`.
    pub fn original_restart_cause(&self) -> Option<&Jvm> {
        let of_restart = |thrown: &&Jvm| thrown.class() == POST_RESTART;
        let mut found = Some(self).filter(of_restart)?.original_cause()?;
        while let Some(earlier) = Some(found).filter(of_restart).and_then(Jvm::original_cause) {
            found = earlier;
        }
        Some(found)
    }

    /// `rootCauseOf`.
    fn root(&self) -> &Jvm {
        std::iter::successors(Some(self), |link| link.cause())
            .last()
            .unwrap_or(self)
    }
}

impl From<&Throwable> for Jvm {
    fn from(thrown: &Throwable) -> Jvm {
        let own = Throwable::new(thrown.class(), thrown.message());
        Jvm {
            own: own.with_superclasses(thrown.superclasses().iter().cloned()),
            cause: thrown.cause().map(|cause| Box::new(Jvm::from(cause))),
            dead: None,
            actor: None,
            original_cause: None,
        }
    }
}

/// `toString`.
impl fmt::Display for Jvm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.own, f)
    }
}

impl fmt::Debug for Jvm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.own, f)?;
        match &self.cause {
            Some(cause) => write!(f, " caused by {cause:?}"),
            None => Ok(()),
        }
    }
}

/// `optionalMessage` of a `PreRestartException`: the class of the message, for the types Pekko has too; any other is `?` (Q-CELL-6).
fn message_class(message: Option<MessageType>) -> String {
    let Some(message) = message else {
        return "None".to_owned();
    };
    let class = match () {
        _ if message.is::<&str>() || message.is::<String>() => "java.lang.String",
        _ if message.is::<Kill>() => "org.apache.pekko.actor.Kill$",
        _ if message.is::<ActorIdentity>() => "org.apache.pekko.actor.ActorIdentity",
        _ if message.is::<Terminated>() => "org.apache.pekko.actor.Terminated",
        _ if message.is::<Failed>() => "org.apache.pekko.dispatch.sysmsg.Failed",
        _ if message.is::<ReceiveTimeout>() => "org.apache.pekko.actor.ReceiveTimeout",
        _ => "?",
    };
    format!("class {class}")
}

/// The exception of an event; one without a failure has `Logging.Error.NoCause`.
pub fn cause(event: &ErrorEvent) -> Jvm {
    event.cause.as_ref().map_or_else(
        || Jvm::new("org.apache.pekko.event.Logging$Error$NoCause$", None),
        Jvm::of,
    )
}

/// `Logging.stackTraceFor` for a `NoStackTrace` exception: its class and message. The other form is a JVM stack trace, which a failure
/// here does not have: nothing is appended (Q-SUP-14).
pub fn stack_trace_text(failure: &Jvm) -> String {
    if !failure.is_a(NO_STACK_TRACE) {
        return String::new();
    }
    let message = failure.message().unwrap_or("null");
    format!(" ({}: {message})", failure.class())
}

/// The text `logFailure` publishes: `getMessage` of the failure, or of its cause when it is an `ActorInitializationException` that has
/// one (looking through the wrapper of a reflective call).
fn logged_message(failure: &Jvm) -> Option<String> {
    let cause = match failure.cause() {
        Some(cause) if failure.is_a(INITIALIZATION) => cause,
        _ => failure,
    };
    let said = match cause.cause() {
        Some(target)
            if !std::ptr::eq(cause, failure)
                && cause.is_a("java.lang.reflect.InvocationTargetException") =>
        {
            target
        }
        _ => cause,
    };
    said.message().map(str::to_owned)
}

/// The message Pekko publishes for `event`.
pub fn message(event: &ErrorEvent) -> Option<String> {
    let thrown = cause(event);
    let text_of = |failure: &Jvm| failure.message().map(str::to_owned);
    Some(match &event.activity {
        Activity::Supervising => return logged_message(&thrown),
        Activity::PreRestart => return thrown.cause().and_then(text_of),
        Activity::PostStop | Activity::RunningTask => return text_of(&thrown),
        Activity::Sending if thrown.is_a(INTERRUPTED) => {
            "interrupted during message send".to_owned()
        }
        // the report of a `NoStackTrace` repeats its message
        Activity::Sending if thrown.is_a(NO_STACK_TRACE) => {
            let said = thrown.message().unwrap_or("null");
            format!("swallowing exception during message send: {said}")
        }
        Activity::EmergencyStop { failure } => {
            let failure = Jvm::of(failure);
            format!(
                "emergency stop: exception in failure handling for class {}{}",
                failure.class(),
                stack_trace_text(&failure)
            )
        }
        Activity::ResumeIntoRestart { failure } => {
            format!("changing Resume into Restart after {}", Jvm::of(failure))
        }
        Activity::IntoCreate { directive, failure } => {
            let directive = match directive {
                Directive::Restart => "Recreate",
                _ => "Resume",
            };
            let failure = failure
                .as_ref()
                .map_or("null".to_owned(), |failure| Jvm::of(failure).to_string());
            format!("changing {directive} into Create after {failure}")
        }
        _ => return event.message.clone(),
    })
}

/// The message Pekko publishes for a warning: that of the failure it is about, if there is one.
pub fn warning_message(event: &WarningEvent) -> Option<String> {
    match &event.cause {
        Some(failure) => logged_message(&Jvm::of(failure)),
        None => event.message.clone(),
    }
}
