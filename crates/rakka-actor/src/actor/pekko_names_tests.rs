// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala (Apache-2.0).
//! The names Pekko gives to the failures of the internal scenarios whose lines were recorded from it. Tests only.

use crate::actor::failure::{Failure, FailureKind, InitializationPhase, RuntimeError};
use crate::actor::scheduler::CloseError;
use crate::actor::{ActorError, RejectedExecution};
use crate::event::{Activity, ErrorEvent};

/// `getClass.getName` of the cause of an event; one without a cause has `Logging.Error.NoCause`.
pub(crate) fn class_of(cause: Option<&Failure>) -> String {
    let Some(cause) = cause else {
        return "org.apache.pekko.event.Logging$Error$NoCause$".to_owned();
    };
    let name = match cause.kind() {
        FailureKind::Killed => "ActorKilledException",
        FailureKind::DeathPact { .. } => "DeathPactException",
        FailureKind::Initialization { phase, .. } => match phase {
            InitializationPhase::PreRestart { .. } => "PreRestartException",
            InitializationPhase::PostRestart { .. } => "PostRestartException",
            _ => "ActorInitializationException",
        },
        FailureKind::Panic { .. } => return "java.lang.RuntimeException".to_owned(),
        _ => {
            let old = cause.downcast_ref::<Named>().map(|named| named.class);
            let rejected = cause
                .downcast_ref::<RejectedExecution>()
                .map(|_| "java.util.concurrent.RejectedExecutionException");
            let refused = cause
                .downcast_ref()
                .map(|e: &ActorError| e.class().java_name());
            let invariant = cause.downcast_ref().and_then(|broken| match broken {
                RuntimeError::RestartNotSuspended { .. }
                | RuntimeError::CreationForAnotherFailure => Some("java.lang.AssertionError"),
                RuntimeError::DispatcherCorrupted => Some("java.lang.IllegalStateException"),
                _ => None,
            });
            // anything else has no name here, so that a wrong error cannot pass for the expected one
            let timeout = cause
                .downcast_ref::<CloseError>()
                .filter(|closing| matches!(closing, CloseError::TimedOut(_)))
                .map(|_| "java.util.concurrent.TimeoutException");
            let named = old.or(refused).or(rejected).or(timeout).or(invariant);
            return named
                .unwrap_or("an error without a name of Pekko")
                .to_owned();
        }
    };
    format!("org.apache.pekko.actor.{name}")
}

/// An error of a test that Pekko names `class`: the oracle harness writes Pekko's names from public values, and a test writes them here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    pub(crate) class: &'static str,
    pub(crate) message: Option<String>,
}

impl std::fmt::Display for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.message {
            Some(message) => write!(f, "{}: {message}", self.class),
            None => f.write_str(self.class),
        }
    }
}

impl std::error::Error for Named {}

/// A user error that Pekko prints as `java.lang.IllegalStateException`.
pub(crate) fn illegal_state(message: &str) -> Failure {
    named("java.lang.IllegalStateException", message)
}

/// A user error that Pekko prints under `class`.
pub(crate) fn named(class: &'static str, message: &str) -> Failure {
    Failure::from(Named {
        class,
        message: Some(message.to_owned()),
    })
}

/// The error of a test that Pekko names, of the cause of an event.
pub(crate) fn named_error(cause: Option<&Failure>) -> &Named {
    cause
        .and_then(Failure::downcast_ref)
        .expect("a named error")
}

/// `getMessage`.
pub(crate) fn message_of(failure: &Failure) -> Option<String> {
    match failure.kind() {
        FailureKind::Killed => Some("Kill".to_owned()),
        FailureKind::Panic { message } => message.clone(),
        _ if failure
            .downcast_ref::<RuntimeError>()
            .is_some_and(|broken| matches!(broken, RuntimeError::DispatcherCorrupted)) =>
        {
            Some(failure.to_string())
        }
        FailureKind::Initialization { actor, cause, .. } => {
            let path = actor.path();
            let text = match cause.downcast_ref() {
                Some(RuntimeError::CellNotMade(_)) => "failure while creating ActorCell".to_owned(),
                Some(RuntimeError::MailboxRequirement { required, got }) => {
                    format!("Actor [{actor:?}] requires mailbox type [{required}] got [{got}]")
                }
                _ => {
                    let root = message_of(cause).unwrap_or("No message available".to_owned());
                    format!("exception during creation, root cause message: [{root}]")
                }
            };
            Some(format!("{path}: {text}"))
        }
        _ => match failure.downcast_ref::<CloseError>() {
            Some(timed_out @ CloseError::TimedOut(_)) => Some(timed_out.to_string()),
            _ => failure
                .downcast_ref::<Named>()
                .and_then(|named| named.message.clone()),
        },
    }
}

/// `toString`.
pub(crate) fn text_of(failure: &Failure) -> String {
    let class = class_of(Some(failure));
    message_of(failure).map_or(class.clone(), |message| format!("{class}: {message}"))
}

/// The message Pekko publishes for `event`: where it is that of the failure, `logFailure` takes the cause of an initialization.
pub(crate) fn published(event: &ErrorEvent) -> String {
    let inner = |cause: &Failure| match cause.kind() {
        FailureKind::Initialization { cause, .. } => match cause.downcast_ref() {
            Some(RuntimeError::CellNotMade(thrown)) => thrown.clone(),
            _ => cause.clone(),
        },
        _ => cause.clone(),
    };
    let message = match (&event.activity, &event.cause) {
        (Activity::Supervising | Activity::PreRestart, Some(cause)) => message_of(&inner(cause)),
        (Activity::PostStop | Activity::RunningTask, Some(cause)) => message_of(cause),
        _ => event.message.clone(),
    };
    message.unwrap_or("null".to_owned())
}
