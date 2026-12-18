// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! The native failure value (ADR-0002, NF-1). Nothing in the runtime uses it yet.

use std::any::TypeId;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use crate::actor::actor_ref::ActorRef;

type BoxedError = Box<dyn Error + Send + Sync + 'static>;

/// What went wrong in an actor, as a value. Cloning shares one allocation, and [`is_same`](Failure::is_same) is the identity an
/// escalation keeps. It is not an `Error`: that keeps `?` working for every user error.
#[derive(Clone)]
pub struct Failure(Arc<Inner>);

struct Inner {
    kind: FailureKind,
    /// What the user returned; none for what the runtime raises.
    error: Option<BoxedError>,
}

#[non_exhaustive]
#[derive(Debug, Clone)]
pub enum FailureKind {
    Recoverable,
    Unrecoverable,
    Killed,
    Panic { message: Option<String> },
    DeathPact { dead: ActorRef },
    Initialization { actor: ActorRef, phase: InitializationPhase, cause: Failure },
}

#[non_exhaustive]
#[derive(Debug, Clone)]
pub enum InitializationPhase {
    Creation,
    PreRestart { original: Failure, message: Option<MessageType> },
    PostRestart { original: Failure },
}

/// The type of a message, never the message: it must not prolong the life of user data.
#[derive(Debug, Clone, Copy)]
pub struct MessageType(TypeId);

impl MessageType {
    pub fn is<T: 'static>(&self) -> bool {
        self.0 == TypeId::of::<T>()
    }
}

impl Failure {
    /// A failure the default strategies do not cover. The same error through `?` is `Recoverable`.
    pub fn unrecoverable(error: impl Error + Send + Sync + 'static) -> Self {
        Self::with(FailureKind::Unrecoverable, Some(Box::new(error)))
    }

    /// `Box<dyn Error>` does not implement `Error`, so `?` cannot take one.
    pub fn from_boxed(error: BoxedError) -> Self {
        Self::with(FailureKind::Recoverable, Some(error))
    }

    fn with(kind: FailureKind, error: Option<BoxedError>) -> Self {
        Failure(Arc::new(Inner { kind, error }))
    }

    pub fn kind(&self) -> &FailureKind {
        &self.0.kind
    }

    /// The user error by its exact type; wrappers are walked with `source()`.
    pub fn downcast_ref<E: Error + 'static>(&self) -> Option<&E> {
        self.0.error.as_deref()?.downcast_ref()
    }

    /// The failure as a link of a `source()` chain.
    pub fn as_error(&self) -> &(dyn Error + Send + Sync + 'static) {
        &*self.0
    }

    pub fn is_same(&self, other: &Failure) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<E: Error + Send + Sync + 'static> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::with(FailureKind::Recoverable, Some(Box::new(error)))
    }
}

/// Only its own level: the rest is read with `source()`, so printing a chain costs no stack frame per link.
impl fmt::Display for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let phase = |phase: &InitializationPhase| match phase {
            InitializationPhase::Creation => "creation",
            InitializationPhase::PreRestart { .. } => "pre_restart",
            InitializationPhase::PostRestart { .. } => "post_restart",
        };
        match (&self.error, &self.kind) {
            (Some(error), _) => fmt::Display::fmt(error, f),
            (None, FailureKind::Recoverable) => f.write_str("recoverable failure"),
            (None, FailureKind::Unrecoverable) => f.write_str("unrecoverable failure"),
            (None, FailureKind::Killed) => f.write_str("actor killed"),
            (None, FailureKind::Panic { message: Some(text) }) => write!(f, "panic: {text}"),
            (None, FailureKind::Panic { message: None }) => f.write_str("panic"),
            (None, FailureKind::DeathPact { dead }) => write!(f, "monitored actor {} terminated", dead.path()),
            (None, FailureKind::Initialization { actor, phase: at, .. }) => {
                write!(f, "actor {} failed in {}", actor.path(), phase(at))
            }
        }
    }
}

impl fmt::Debug for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Error for Inner {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match (&self.error, &self.kind) {
            (Some(error), _) => error.source(),
            (None, FailureKind::Initialization { cause, .. }) => Some(cause.as_error()),
            _ => None,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// As shallow as `Display`, so the `Debug` of a [`FailureKind`] holding a cause is too.
impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// An owned `Error` for a type that keeps a failure as its `source()`.
impl From<Failure> for BoxedError {
    fn from(failure: Failure) -> Self {
        struct Owned(Failure);
        impl fmt::Display for Owned {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }
        impl fmt::Debug for Owned {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(&self.0, f)
            }
        }
        impl Error for Owned {
            fn source(&self) -> Option<&(dyn Error + 'static)> {
                self.0.as_error().source()
            }
        }
        Box::new(Owned(failure))
    }
}

#[cfg(test)]
#[path = "failure_tests.rs"]
mod failure_tests;
