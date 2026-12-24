// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala, actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/BehaviorImpl.scala and actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/Behaviors.scala (Apache-2.0).
//! The behavior of a typed actor, as a value.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::release::{Captures, release};
use crate::shared::Shared;

/// How an actor reacts to its next message of type `M`. Built only with [`behaviors`]. A clone is the
/// same behavior: one value can be the initial behavior of many actors, whatever `M` is.
pub struct Behavior<M>(pub(crate) Form<DynFactory<M>, DynHandlers<M>>);

type DynFactory<M> = Arc<dyn Factory<M>>;
type DynHandlers<M> = Arc<dyn Handlers<M>>;

/// Runs at every start of the value, so it can be neither consumed nor replaced by its result.
pub(crate) trait Factory<M>: Captures {
    fn make(&self, ctx: &mut ActorContext<M>) -> Behavior<M>;
}

impl<M, F: Fn(&mut ActorContext<M>) -> Behavior<M> + Send + Sync> Factory<M> for F {
    fn make(&self, ctx: &mut ActorContext<M>) -> Behavior<M> {
        self(ctx)
    }
}

/// The handlers behind a trait object, so that they can be released without knowing `M`.
pub(crate) trait Handlers<M>: Captures {
    fn handlers(&self) -> &Receive<M>;
}

impl<M> Handlers<M> for Receive<M> {
    fn handlers(&self) -> &Receive<M> {
        self
    }
}

/// A behavior can own others through what its closures capture. See `release` for the order in which they go.
impl<M> Drop for Behavior<M> {
    fn drop(&mut self) {
        match std::mem::replace(&mut self.0, Form::Same) {
            Form::Deferred(factory) => release(factory),
            Form::Receive(handlers) => release(handlers),
            Form::Same | Form::Unhandled | Form::Stopped | Form::Failed => {}
        }
    }
}

/// `F` is the factory and `R` the handlers, so that `Clone` asks nothing of the message type.
#[derive(Clone)]
pub(crate) enum Form<F, R> {
    Same,
    Unhandled,
    Stopped,
    #[cfg_attr(not(test), expect(dead_code, reason = "no public way to build it yet"))]
    Failed,
    #[cfg_attr(not(test), expect(dead_code, reason = "no public way to build it yet"))]
    Deferred(F),
    #[cfg_attr(not(test), expect(dead_code, reason = "no public way to build it yet"))]
    Receive(R),
}

/// What a factory and a handler receive. Its public shape is not decided.
pub(crate) struct ActorContext<M>(pub(crate) PhantomData<fn(M)>);

pub(crate) type MessageHandler<M> =
    Box<dyn Fn(&mut ActorContext<M>, Shared<M>) -> Behavior<M> + Send + Sync>;

pub(crate) type SignalHandler<M> =
    Box<dyn Fn(&mut ActorContext<M>, Signal) -> Behavior<M> + Send + Sync>;

/// The form that receives. The closure types are internal: nothing public depends on them.
pub(crate) struct Receive<M> {
    pub(crate) on_message: MessageHandler<M>,
    pub(crate) on_signal: Option<SignalHandler<M>>,
}

/// Private until Q-T-SIG-1 is decided.
#[derive(Clone, Copy)]
pub(crate) enum Signal {
    #[cfg_attr(not(test), expect(dead_code, reason = "no production user until #863"))]
    PostStop,
}

impl<M> Clone for Behavior<M> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<M> Behavior<M> {
    /// Refuses `same` and `unhandled`: an actor that starts has no previous behavior to go back to.
    /// `stopped` is accepted. A deferred behavior is accepted without running its factory.
    pub fn validate_as_initial(self) -> Result<Self, InvalidInitialBehavior> {
        let behavior = match self.0 {
            Form::Same => "Same",
            Form::Unhandled => "Unhandled",
            _ => return Ok(self),
        };
        Err(InvalidInitialBehavior { behavior })
    }

    /// False for a behavior that is stopped or failed.
    pub fn is_alive(&self) -> bool {
        !matches!(self.0, Form::Stopped | Form::Failed)
    }

    pub fn is_unhandled(&self) -> bool {
        matches!(self.0, Form::Unhandled)
    }

    /// True for a behavior whose factory has not run yet.
    pub fn is_deferred(&self) -> bool {
        matches!(self.0, Form::Deferred(_))
    }
}

/// The behavior cannot be the first one of an actor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidInitialBehavior {
    behavior: &'static str,
}

impl fmt::Display for InvalidInitialBehavior {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot use {} as initial behavior", self.behavior)
    }
}

impl std::error::Error for InvalidInitialBehavior {}

/// The behaviors an application can name.
pub mod behaviors {
    use super::{Behavior, Form};

    /// Keeps the current behavior.
    pub fn same<M>() -> Behavior<M> {
        Behavior(Form::Same)
    }

    /// Keeps the current behavior and says that the message was not handled.
    pub fn unhandled<M>() -> Behavior<M> {
        Behavior(Form::Unhandled)
    }

    /// Ends the actor.
    pub fn stopped<M>() -> Behavior<M> {
        Behavior(Form::Stopped)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use super::*;

    /// Not `Clone`: a behavior must not ask it of its messages.
    struct Message;

    fn deferred(
        factory: impl Fn(&mut ActorContext<Message>) -> Behavior<Message> + Send + Sync + 'static,
    ) -> Behavior<Message> {
        Behavior(Form::Deferred(Arc::new(factory)))
    }

    /// What a start does with a deferred behavior; the interpreter itself is A4-S-21.
    fn run_factory(behavior: &Behavior<Message>) -> Behavior<Message> {
        let Form::Deferred(factory) = &behavior.0 else {
            panic!("the behavior is not deferred");
        };
        factory.make(&mut ActorContext(PhantomData))
    }

    fn every_form() -> [(&'static str, Behavior<Message>); 5] {
        [
            ("same", behaviors::same()),
            ("unhandled", behaviors::unhandled()),
            ("stopped", behaviors::stopped()),
            ("failed", Behavior(Form::Failed)),
            ("deferred", deferred(|_| behaviors::stopped())),
        ]
    }

    fn forms_where(query: impl Fn(&Behavior<Message>) -> bool) -> Vec<&'static str> {
        let forms = every_form().into_iter();
        forms
            .filter(|(_, form)| query(form))
            .map(|(name, _)| name)
            .collect()
    }

    fn refusal(behavior: Behavior<Message>) -> Option<String> {
        behavior
            .validate_as_initial()
            .err()
            .map(|error| error.to_string())
    }

    #[test]
    fn same_is_refused_as_the_initial_behavior() {
        let expected = "cannot use Same as initial behavior";
        assert_eq!(refusal(behaviors::same()).as_deref(), Some(expected));
    }

    #[test]
    fn unhandled_is_refused_as_the_initial_behavior() {
        let expected = "cannot use Unhandled as initial behavior";
        assert_eq!(refusal(behaviors::unhandled()).as_deref(), Some(expected));
    }

    #[test]
    fn stopped_is_accepted_as_the_initial_behavior() {
        let accepted = behaviors::stopped::<Message>().validate_as_initial();
        assert!(matches!(accepted, Ok(Behavior(Form::Stopped))));
    }

    #[test]
    fn a_deferred_behavior_is_accepted_without_running_its_factory() {
        let ran = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&ran);
        let initial = deferred(move |_| {
            seen.store(true, Ordering::Relaxed);
            behaviors::stopped()
        });
        let accepted = initial.validate_as_initial();
        assert!(matches!(accepted, Ok(Behavior(Form::Deferred(_)))));
        assert!(!ran.load(Ordering::Relaxed));
    }

    #[test]
    fn one_value_starts_twice_from_its_initial_state() {
        let states = Arc::new(Mutex::new(Vec::new()));
        let created = Arc::clone(&states);
        let initial = deferred(move |_| {
            let state = Arc::new(AtomicU32::new(0));
            created.lock().unwrap().push(state);
            behaviors::stopped()
        });

        run_factory(&initial);
        states.lock().unwrap()[0].store(7, Ordering::Relaxed);
        run_factory(&initial.clone());

        let values: Vec<u32> = states
            .lock()
            .unwrap()
            .iter()
            .map(|state| state.load(Ordering::Relaxed))
            .collect();
        assert_eq!(values, [7, 0]);
    }

    #[test]
    fn state_captured_by_the_factory_is_shared_by_the_starts() {
        let stop_in_setup = AtomicBool::new(false);
        let initial = deferred(move |_| {
            if stop_in_setup.swap(true, Ordering::Relaxed) {
                behaviors::stopped()
            } else {
                deferred(|_| behaviors::stopped())
            }
        });

        assert!(matches!(run_factory(&initial).0, Form::Deferred(_)));
        assert!(matches!(run_factory(&initial.clone()).0, Form::Stopped));
    }

    #[test]
    fn only_stopped_and_failed_are_not_alive() {
        assert_eq!(forms_where(|form| !form.is_alive()), ["stopped", "failed"]);
    }

    #[test]
    fn only_unhandled_is_unhandled() {
        assert_eq!(forms_where(Behavior::is_unhandled), ["unhandled"]);
    }

    #[test]
    fn only_a_deferred_behavior_is_deferred() {
        assert_eq!(forms_where(Behavior::is_deferred), ["deferred"]);
    }

    #[test]
    fn validation_hands_back_every_other_form_as_it_was() {
        let accepted: Vec<_> = every_form()
            .into_iter()
            .filter_map(|(name, form)| Some((name, form.validate_as_initial().ok()?)))
            .collect();

        let names: Vec<_> = accepted.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["stopped", "failed", "deferred"]);
        assert!(matches!(accepted[0].1.0, Form::Stopped));
        assert!(matches!(accepted[1].1.0, Form::Failed));
        assert!(matches!(run_factory(&accepted[2].1).0, Form::Stopped));
    }
}
