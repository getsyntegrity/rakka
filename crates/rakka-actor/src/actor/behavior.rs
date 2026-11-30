// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! `behaviorStack`: what `context.become` and `context.unbecome` change (`ActorCell.scala:621-634,641-659`).

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use crate::actor::fault::{Throwable, throw};
use crate::actor::props::{Actor, ActorContext, AnyMessage};

type Handler = dyn FnMut(&mut (dyn Actor + 'static), &mut ActorContext, &AnyMessage) -> bool + Send;

/// A behavior given to `become`, its actor type erased. The cell holds a reference of its own while it runs, so one that
/// replaces itself stays alive until it returns.
#[derive(Clone)]
pub(crate) struct Behavior(Arc<Mutex<Handler>>);

impl Behavior {
    /// `behavior` as the stack keeps it. Run on an actor that is not an `A`, it fails that actor.
    pub(crate) fn of<A: Actor>(
        mut behavior: impl FnMut(&mut A, &mut ActorContext, &AnyMessage) -> bool + Send + 'static,
    ) -> Behavior {
        Behavior::erased(move |actor, ctx, msg| {
            let class = actor.class_name();
            let actor: &mut dyn Any = actor;
            let Some(actor) = actor.downcast_mut::<A>() else {
                let wanted = std::any::type_name::<A>();
                let message = format!("class {class} cannot be cast to class {wanted}");
                throw(Throwable::new(
                    "java.lang.ClassCastException",
                    Some(&message),
                ));
            };
            behavior(actor, ctx, msg)
        })
    }

    /// The `receive` of an instance that a restart replaced, which the new one still runs (see [`BehaviorStack`]).
    fn receive_of(mut replaced: Box<dyn Actor>) -> Behavior {
        Behavior::erased(move |_, ctx, msg| replaced.receive(ctx, msg))
    }

    fn erased(
        handler: impl FnMut(&mut (dyn Actor + 'static), &mut ActorContext, &AnyMessage) -> bool
        + Send
        + 'static,
    ) -> Behavior {
        Behavior(Arc::new(Mutex::new(handler)))
    }

    /// Whether the message was handled. What a call before this one threw does not disable the behavior.
    pub(crate) fn apply(
        &self,
        actor: &mut (dyn Actor + 'static),
        ctx: &mut ActorContext,
        msg: &AnyMessage,
    ) -> bool {
        let mut handler = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (*handler)(actor, ctx, msg)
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

/// `unbecome` read `actor.receive` while there was no actor: the `NullPointerException` of the JVM.
pub(crate) struct NoActorYet;

impl BehaviorStack {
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
    pub(crate) fn pop(&mut self) -> Result<Vec<Entry>, NoActorYet> {
        if self.entries.len() > 1 {
            return Ok(self.entries.pop().into_iter().collect());
        }
        let receive = match self.constructing {
            None => Entry::Receive,
            Some(true) => Entry::ReplacedReceive,
            Some(false) => return Err(NoActorYet),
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
