// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! Starts a behavior and determines which one follows a message or a signal, without an actor runtime.

use crate::behavior::{ActorContext, Behavior, Form, Receive, Signal, behaviors};
use crate::shared::Shared;

/// Runs deferred behaviors until a concrete one is left; a chain that never ends never returns.
pub(crate) fn start<M>(mut behavior: Behavior<M>, ctx: &mut ActorContext<M>) -> Behavior<M> {
    while let Form::Deferred(factory) = &behavior.0 {
        let next = factory.make(ctx);
        behavior = next;
    }
    behavior
}

/// The behavior that follows `current`, given what it returned.
#[cfg_attr(not(test), expect(dead_code, reason = "no production user until #863"))]
pub(crate) fn canonicalize<M>(
    mut behavior: Behavior<M>,
    mut current: Behavior<M>,
    ctx: &mut ActorContext<M>,
) -> Behavior<M> {
    while let Form::Deferred(factory) = &behavior.0 {
        let next = factory.make(ctx);
        current = std::mem::replace(&mut behavior, next);
    }
    match &behavior.0 {
        Form::Same | Form::Unhandled => current,
        _ => behavior,
    }
}

#[cfg_attr(not(test), expect(dead_code, reason = "no production user until #863"))]
pub(crate) fn interpret_message<M>(
    behavior: &Behavior<M>,
    ctx: &mut ActorContext<M>,
    message: Shared<M>,
) -> Result<Behavior<M>, &'static str> {
    interpret(behavior, ctx, |receive, ctx| {
        (receive.on_message)(ctx, message)
    })
}

#[cfg_attr(not(test), expect(dead_code, reason = "no production user until #863"))]
pub(crate) fn interpret_signal<M>(
    behavior: &Behavior<M>,
    ctx: &mut ActorContext<M>,
    signal: Signal,
) -> Result<Behavior<M>, &'static str> {
    interpret(behavior, ctx, |receive, ctx| match &receive.on_signal {
        Some(on_signal) => on_signal(ctx, signal),
        None => behaviors::unhandled(),
    })
}

/// Only a receiving behavior runs a handler, and what the handler returns is started.
fn interpret<M>(
    behavior: &Behavior<M>,
    ctx: &mut ActorContext<M>,
    handle: impl FnOnce(&Receive<M>, &mut ActorContext<M>) -> Behavior<M>,
) -> Result<Behavior<M>, &'static str> {
    match &behavior.0 {
        Form::Same => Err("cannot execute with [Same] as behavior"),
        Form::Unhandled => Err("cannot execute with [Unhandled] as behavior"),
        Form::Deferred(_) => Err("deferred [Deferred] should not be passed to interpreter"),
        Form::Stopped | Form::Failed => Ok(behavior.clone()),
        Form::Receive(receive) => {
            let next = handle(receive.handlers(), ctx);
            Ok(start(next, ctx))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::marker::PhantomData;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::behavior::SignalHandler;

    /// Not `Clone`: the interpreter must not ask it of its messages.
    struct Message(u8);

    type B = Behavior<Message>;
    type Ctx = ActorContext<Message>;
    type Log = Arc<Mutex<Vec<&'static str>>>;

    fn ctx() -> Ctx {
        ActorContext(PhantomData)
    }

    fn setup(factory: impl Fn(&mut Ctx) -> B + Send + Sync + 'static) -> B {
        Behavior(Form::Deferred(Arc::new(factory)))
    }

    fn receive(
        on_message: impl Fn(&mut Ctx, Shared<Message>) -> B + Send + Sync + 'static,
        on_signal: Option<SignalHandler<Message>>,
    ) -> B {
        let on_message = Box::new(on_message);
        Behavior(Form::Receive(Arc::new(Receive {
            on_message,
            on_signal,
        })))
    }

    fn form(behavior: &B) -> &'static str {
        match behavior.0 {
            Form::Same => "same",
            Form::Unhandled => "unhandled",
            Form::Stopped => "stopped",
            Form::Failed => "failed",
            Form::Deferred(_) => "deferred",
            Form::Receive(_) => "receive",
        }
    }

    fn on_message(behavior: &B) -> Result<&'static str, &'static str> {
        interpret_message(behavior, &mut ctx(), Shared::new(Message(0))).map(|next| form(&next))
    }

    fn on_post_stop(behavior: &B) -> Result<&'static str, &'static str> {
        interpret_signal(behavior, &mut ctx(), Signal::PostStop).map(|next| form(&next))
    }

    #[test]
    fn nested_setups_start_once_each_the_outer_one_first() {
        let log = Log::default();
        let seen = Arc::clone(&log);
        let outer = setup(move |_| {
            seen.lock().unwrap().push("outer");
            let seen = Arc::clone(&seen);
            setup(move |_| {
                seen.lock().unwrap().push("inner");
                behaviors::stopped()
            })
        });
        let started = start(outer, &mut ctx());
        let ran = log.lock().unwrap().clone();
        assert_eq!((ran, form(&started)), (vec!["outer", "inner"], "stopped"));
    }

    #[test]
    fn same_unhandled_and_deferred_cannot_be_executed() {
        let refused = [
            behaviors::same(),
            behaviors::unhandled(),
            setup(|_| behaviors::stopped()),
        ]
        .map(|behavior| (on_message(&behavior), on_post_stop(&behavior)));
        let expected = [
            "cannot execute with [Same] as behavior",
            "cannot execute with [Unhandled] as behavior",
            "deferred [Deferred] should not be passed to interpreter",
        ]
        .map(|text| (Err(text), Err(text)));
        assert_eq!(refused, expected);
    }

    #[test]
    fn the_handler_receives_the_very_message_that_was_given() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        let receiving = receive(
            move |_, message| {
                let address = std::ptr::from_ref::<Message>(&message) as usize;
                record.lock().unwrap().push((address, (*message).0));
                behaviors::same()
            },
            None,
        );
        let message = Shared::new(Message(7));
        let given = std::ptr::from_ref::<Message>(&message) as usize;
        let _ = interpret_message(&receiving, &mut ctx(), message);
        assert_eq!(*seen.lock().unwrap(), [(given, 7)]);
    }

    #[test]
    fn canonicalize_resolves_special_behaviors_against_the_current_one() {
        let next = [
            behaviors::same(),
            behaviors::unhandled(),
            Behavior(Form::Failed),
            setup(|_| Behavior(Form::Failed)),
        ]
        .map(|behavior| form(&canonicalize(behavior, behaviors::stopped(), &mut ctx())));
        assert_eq!(next, ["stopped", "stopped", "failed", "failed"]);
    }

    #[test]
    fn a_deferred_behavior_that_returns_same_canonicalizes_to_itself() {
        let deferred = setup(|_| behaviors::same());
        let next = canonicalize(deferred, behaviors::stopped(), &mut ctx());
        assert_eq!(form(&next), "deferred");
    }

    #[test]
    fn the_result_tells_unhandled_from_same() {
        let unhandling = receive(|_, _| behaviors::unhandled(), None);
        let keeping = receive(|_, _| behaviors::same(), None);
        let results = (on_message(&unhandling), on_message(&keeping));
        assert_eq!(results, (Ok("unhandled"), Ok("same")));
    }

    #[test]
    fn a_deferred_result_is_already_started() {
        let stopping = receive(|_, _| setup(|_| behaviors::stopped()), None);
        let keeping = receive(|_, _| setup(|_| behaviors::same()), None);
        let results = (on_message(&stopping), on_message(&keeping));
        assert_eq!(results, (Ok("stopped"), Ok("same")));
    }

    #[test]
    fn stopped_and_failed_are_interpreted_as_themselves() {
        let results = [behaviors::stopped(), Behavior(Form::Failed)]
            .map(|behavior| (on_message(&behavior), on_post_stop(&behavior)));
        let expected = ["stopped", "failed"].map(|name| (Ok(name), Ok(name)));
        assert_eq!(results, expected);
    }

    #[test]
    fn post_stop_reaches_the_signal_handler_only() {
        let log = Log::default();
        let (messages, signals) = (Arc::clone(&log), Arc::clone(&log));
        let receiving = receive(
            move |_, _| {
                messages.lock().unwrap().push("message");
                behaviors::same()
            },
            Some(Box::new(move |_: &mut Ctx, _: Signal| {
                signals.lock().unwrap().push("signal");
                behaviors::same()
            })),
        );
        let _ = on_post_stop(&receiving);
        assert_eq!(*log.lock().unwrap(), ["signal"]);
    }

    #[test]
    fn without_a_signal_handler_a_signal_is_unhandled() {
        let receiving = receive(|_, _| behaviors::same(), None);
        assert_eq!(on_post_stop(&receiving), Ok("unhandled"));
    }

    #[test]
    fn a_factory_that_returns_same_or_unhandled_is_refused_after_the_start() {
        let refused = [
            setup(|_| behaviors::same()),
            setup(|_| behaviors::unhandled()),
            setup(|_| setup(|_| behaviors::same())),
        ]
        .map(|behavior| {
            let started = start(behavior, &mut ctx()).validate_as_initial();
            started.err().map(|error| error.to_string())
        });
        let expected = ["Same", "Unhandled", "Same"]
            .map(|name| Some(format!("cannot use {name} as initial behavior")));
        assert_eq!(refused, expected);
    }

    fn on_a_small_stack(scenario: fn()) {
        let test = std::thread::current();
        let small = std::thread::Builder::new()
            .name(test.name().unwrap_or("small stack").into())
            .stack_size(64 << 10);
        small.spawn(scenario).unwrap().join().unwrap();
    }

    /// A million setups, each returning the next. Every link stays shared with the factory before it, so releasing the
    /// chain as it is evaluated frees one link at a time: nothing here needs a stack-safe destructor.
    fn chain_of_setups() -> B {
        (0..1_000_000).fold(behaviors::stopped(), |inner, _| {
            setup(move |_| inner.clone())
        })
    }

    #[test]
    fn a_deep_chain_of_setups_starts_on_a_small_stack() {
        on_a_small_stack(|| assert_eq!(form(&start(chain_of_setups(), &mut ctx())), "stopped"));
    }

    #[test]
    fn a_deep_chain_of_setups_canonicalizes_on_a_small_stack() {
        on_a_small_stack(|| {
            let next = canonicalize(chain_of_setups(), behaviors::same(), &mut ctx());
            assert_eq!(form(&next), "stopped");
        });
    }

    struct Note(Log, &'static str);

    impl Drop for Note {
        fn drop(&mut self) {
            self.0.lock().unwrap().push(self.1);
        }
    }

    /// Three setups; only the first owns a `Note`, so the log tells when that one is released. Two cannot tell
    /// keeping the previous behavior from keeping the whole chain.
    fn three_setups(log: &Log) -> B {
        let first = Note(Arc::clone(log), "first released");
        let log = Arc::clone(log);
        setup(move |_| {
            let _ = &first;
            let log = Arc::clone(&log);
            setup(move |_| {
                log.lock().unwrap().push("second runs");
                let log = Arc::clone(&log);
                setup(move |_| {
                    log.lock().unwrap().push("third runs");
                    behaviors::stopped()
                })
            })
        })
    }

    #[test]
    fn start_releases_each_factory_before_the_next_runs() {
        let log = Log::default();
        let _ = start(three_setups(&log), &mut ctx());
        let expected = ["first released", "second runs", "third runs"];
        assert_eq!(*log.lock().unwrap(), expected);
    }

    #[test]
    fn canonicalize_keeps_only_the_previous_factory_while_the_next_runs() {
        let log = Log::default();
        let _ = canonicalize(three_setups(&log), behaviors::same(), &mut ctx());
        let expected = ["second runs", "first released", "third runs"];
        assert_eq!(*log.lock().unwrap(), expected);
    }
}
