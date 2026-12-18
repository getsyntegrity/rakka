// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! `behaviorStack`: what `context.become` and `context.unbecome` change (`ActorCell.scala:621-634,641-659`).

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled};

/// The actor as `Any`, whatever the size of the type it is seen through; every type that can be an actor has it.
#[doc(hidden)]
pub trait ActorAsAny: Any {
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Any> ActorAsAny for T {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// `Actor.emptyBehavior`: a behavior that handles no message, for [`ActorContext::become_behavior`].
pub fn empty_behavior<A: Actor>(
    _: &mut A,
    _: &mut ActorContext,
    _: &AnyMessage,
) -> Result<Handled, Failure> {
    Ok(Handled::No)
}

/// `Actor.ignoringBehavior`: a behavior that consumes every message and does nothing with it.
pub fn ignoring_behavior<A: Actor>(
    _: &mut A,
    _: &mut ActorContext,
    _: &AnyMessage,
) -> Result<Handled, Failure> {
    Ok(Handled::Yes)
}

/// A behavior was given a message for an actor that is not of the type it was written for. Both are type paths.
#[non_exhaustive]
#[derive(Debug, Clone)]
pub struct WrongActorType {
    pub actor: &'static str,
    pub wanted: &'static str,
}

impl fmt::Display for WrongActorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a behavior of {} cannot run on {}",
            self.wanted, self.actor
        )
    }
}

impl std::error::Error for WrongActorType {}

/// `unbecome` in a factory that replaces no instance: there is no actor yet whose `receive` it could go back to.
#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
pub struct UnbecomeError {}

impl fmt::Display for UnbecomeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("there is no actor yet to go back to its receive")
    }
}

impl std::error::Error for UnbecomeError {}

/// What a behavior answers; `Err` is the type it wants when the actor is of another.
type Ran = Result<Result<Handled, Failure>, &'static str>;
type Handler = dyn FnMut(&mut dyn Any, &mut ActorContext, &AnyMessage) -> Ran + Send;

/// A behavior given to `become`, its actor type erased. The cell holds a reference of its own while it runs, so one that
/// replaces itself stays alive until it returns.
#[derive(Clone)]
pub(crate) struct Behavior(Arc<Mutex<Handler>>);

impl Behavior {
    /// `behavior` as the stack keeps it. Run on an actor that is not an `A`, it fails that actor.
    pub(crate) fn of<A: Actor>(
        mut behavior: impl FnMut(&mut A, &mut ActorContext, &AnyMessage) -> Result<Handled, Failure>
        + Send
        + 'static,
    ) -> Behavior {
        Behavior::erased(move |actor, ctx, msg| match actor.downcast_mut::<A>() {
            Some(actor) => Ok(behavior(actor, ctx, msg)),
            None => Err(std::any::type_name::<A>()),
        })
    }

    /// The `receive` of an instance that a restart replaced, which the new one still runs (see [`BehaviorStack`]).
    fn receive_of(mut replaced: Box<dyn Actor>) -> Behavior {
        Behavior::erased(move |_, ctx, msg| Ok(replaced.receive(ctx, msg)))
    }

    fn erased(
        handler: impl FnMut(&mut dyn Any, &mut ActorContext, &AnyMessage) -> Ran + Send + 'static,
    ) -> Behavior {
        Behavior(Arc::new(Mutex::new(handler)))
    }

    /// Whether the message was handled. What a call before this one threw does not disable the behavior.
    fn apply<A: Actor + ?Sized>(
        &self,
        actor: &mut A,
        ctx: &mut ActorContext,
        msg: &AnyMessage,
    ) -> Result<Handled, Failure> {
        let mut handler = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let ran = (*handler)(ActorAsAny::as_any_mut(actor), ctx, msg);
        drop(handler);
        ran.unwrap_or_else(|wanted| {
            let actor = actor.class_name();
            Err(WrongActorType { actor, wanted }.into())
        })
    }
}

/// The `receive` parameter of [`Actor::around_receive`]: the current behavior of the actor, its own `receive` unless it
/// became another.
pub struct CurrentReceive(pub(crate) Option<Behavior>);

impl CurrentReceive {
    /// `receive.applyOrElse`: runs the behavior on `actor`; `Handled::No` if it does not handle the message.
    pub fn apply<A: Actor + ?Sized>(
        &self,
        actor: &mut A,
        ctx: &mut ActorContext,
        msg: &AnyMessage,
    ) -> Result<Handled, Failure> {
        match &self.0 {
            Some(behavior) => behavior.apply(actor, ctx, msg),
            None => actor.receive(ctx, msg),
        }
    }
}

/// One element of the stack.
pub(crate) enum Entry {
    /// `actor.receive`
    Receive,
    Become(Behavior),
    /// `actor.receive` read by a constructor that runs for a restart: `actor` is still the instance being replaced
    ReplacedReceive,
}

/// The behaviors of one actor, the current one last. Every method that removes elements hands them back, for the caller to
/// drop outside its locks: they own what the user's closures captured.
#[derive(Default)]
pub(crate) struct BehaviorStack {
    entries: Vec<Entry>,
    /// while the factory runs: whether there is an instance it replaces
    constructing: Option<bool>,
}

impl BehaviorStack {
    /// `emptyBehaviorStack`: no instance was made yet, or its fields were cleared.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The behavior to run; `None` for the actor's own `receive`.
    pub(crate) fn current(&self) -> Option<Behavior> {
        match self.entries.last() {
            Some(Entry::Become(behavior)) => Some(behavior.clone()),
            _ => None,
        }
    }

    /// `become(behavior, discardOld)`.
    pub(crate) fn push(&mut self, behavior: Behavior, discard_old: bool) -> Option<Entry> {
        let replaced = if discard_old {
            self.entries.pop()
        } else {
            None
        };
        self.entries.push(Entry::Become(behavior));
        replaced
    }

    /// `unbecome()`: drop the current behavior; with at most one left, `actor.receive` is the only one.
    pub(crate) fn pop(&mut self) -> Result<Vec<Entry>, UnbecomeError> {
        if self.entries.len() > 1 {
            return Ok(self.entries.pop().into_iter().collect());
        }
        let receive = match self.constructing {
            None => Entry::Receive,
            Some(true) => Entry::ReplacedReceive,
            Some(false) => return Err(UnbecomeError {}),
        };
        Ok(std::mem::replace(&mut self.entries, vec![receive]))
    }

    /// `behaviorStack = emptyBehaviorStack` before the factory runs.
    pub(crate) fn start_construction(&mut self, replaces_an_instance: bool) -> Vec<Entry> {
        self.constructing = Some(replaces_an_instance);
        std::mem::take(&mut self.entries)
    }

    /// The factory returned: an actor whose constructor did not `become` runs its `receive`. `replaced` is returned unless
    /// the new instance goes on running its `receive`.
    pub(crate) fn finish_construction(
        &mut self,
        replaced: Option<Box<dyn Actor>>,
    ) -> Option<Box<dyn Actor>> {
        self.constructing = None;
        if self.entries.is_empty() {
            self.entries.push(Entry::Receive);
        }
        let kept = |entry: &Entry| matches!(entry, Entry::ReplacedReceive);
        let Some(oldest) = self.entries.iter().position(kept) else {
            return replaced;
        };
        // only the oldest element can be one: it is what `unbecome` leaves as the whole stack
        if let Some(replaced) = replaced {
            self.entries[oldest] = Entry::Become(Behavior::receive_of(replaced));
        }
        None
    }

    /// `clearActorFields`: the stack of the instance that goes.
    pub(crate) fn clear(&mut self) -> Vec<Entry> {
        self.constructing = None;
        std::mem::take(&mut self.entries)
    }
}
