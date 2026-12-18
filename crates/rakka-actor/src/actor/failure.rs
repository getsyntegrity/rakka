// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! The native failure value (ADR-0002, NF-1). Nothing in the runtime uses it yet.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::drop_guarded;

type BoxedError = Box<dyn Error + Send + Sync + 'static>;

/// What went wrong in an actor, as a value. Cloning shares one allocation and `is_same` is the
/// identity an escalation keeps. It is not an `Error`, so `?` takes every user error.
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
    Panic {
        message: Option<String>,
    },
    DeathPact {
        dead: ActorRef,
    },
    Initialization {
        actor: ActorRef,
        phase: InitializationPhase,
        cause: Failure,
    },
}

#[non_exhaustive]
#[derive(Debug, Clone)]
pub enum InitializationPhase {
    Creation,
    PreRestart {
        original: Failure,
        message: Option<MessageType>,
    },
    PostRestart {
        original: Failure,
    },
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
    /// A failure the default strategies do not cover. Through `?` the same error is `Recoverable`.
    pub fn unrecoverable(error: impl Error + Send + Sync + 'static) -> Self {
        Self::with(FailureKind::Unrecoverable, Some(Box::new(error)))
    }

    /// `Box<dyn Error>` is not an `Error`, so `?` cannot take one. A box made from a `Failure` gives that same failure back.
    pub fn from_boxed(error: BoxedError) -> Self {
        match error.downcast::<Arc<Inner>>() {
            Ok(failure) => Failure(*failure),
            Err(error) => Self::with(FailureKind::Recoverable, Some(error)),
        }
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

/// `Arc<Inner>` is an `Error` that keeps the text and the `source()` of the failure.
impl From<Failure> for BoxedError {
    fn from(failure: Failure) -> Self {
        Box::new(failure.0)
    }
}

/// Only its own level: the rest is read with `source()`, so no link costs a stack frame.
impl fmt::Display for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.error, &self.kind) {
            (Some(error), _) => fmt::Display::fmt(error, f),
            (_, FailureKind::Killed) => f.write_str("actor killed"),
            (
                _,
                FailureKind::Panic {
                    message: Some(text),
                },
            ) => write!(f, "panic: {text}"),
            (_, FailureKind::Panic { .. }) => f.write_str("panic"),
            (_, FailureKind::DeathPact { dead }) => write!(f, "{} terminated", dead.path()),
            (_, FailureKind::Initialization { actor, .. }) => {
                write!(f, "{} failed to initialize", actor.path())
            }
            _ => f.write_str("failure"),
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
            (_, FailureKind::Initialization { cause, .. }) => Some(cause.as_error()),
            _ => None,
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// As shallow as `Display`, so the `Debug` of a `FailureKind` holding a cause is too.
impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

type Held = Box<dyn Any + Send>;

thread_local! {
    /// `Some` while a failure of this thread is dropped: nested drops queue here for the outermost.
    static DETACHED: RefCell<Option<Vec<Held>>> = const { RefCell::new(None) };
}

/// A chain of any length, also through user errors holding a `Failure`, costs no frame per link.
/// `Inner` drops, not `Failure`: only the last clone runs it, even when two threads race for it.
impl Drop for Inner {
    fn drop(&mut self) {
        let kind = std::mem::replace(&mut self.kind, FailureKind::Killed);
        let mut held: Vec<Held> = vec![Box::new(kind)];
        held.extend(self.error.take().map(|error| Box::new(error) as Held));
        let outermost = DETACHED.try_with(|queue| {
            let mut queue = queue.borrow_mut();
            let nested = queue.is_some();
            queue.get_or_insert_default().append(&mut held);
            !nested
        });
        // `Err`: the thread is ending, and `held` is dropped here in place
        if outermost != Ok(true) {
            return;
        }
        while let Some(next) = DETACHED.with_borrow_mut(|queue| queue.as_mut()?.pop()) {
            drop_guarded(next); // a user `Drop` that panics must not leave the queue open
        }
        DETACHED.with_borrow_mut(|queue| *queue = None);
    }
}

#[cfg(test)]
#[path = "failure_tests.rs"]
mod failure_tests;
