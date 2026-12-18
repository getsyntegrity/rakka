// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:1335-1368 (Apache-2.0).
//! `TerminationCallbacks`: what runs between the provider's termination and `whenTerminated`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};

use crate::actor::cell::throwable_of;
use crate::actor::execution_context::report_failure;
use crate::actor::fault::Throwable;
use crate::actor::scheduler::Scheduler;
use crate::actor::system::{Promise, TerminationFuture};
use crate::dispatch::Terminated;
use crate::dispatch::dispatcher::Dispatcher;
use crate::event::EventStream;

type Callback = Box<dyn FnOnce() + Send>;

/// What `provider.terminationFuture` answers.
pub(crate) type Outcome = Result<Terminated, Throwable>;

pub(crate) struct TerminationCallbacks {
    /// `None` once the provider terminated: nothing more can be registered.
    registered: Mutex<Option<Vec<Callback>>>,
    /// `done`: `whenTerminated`.
    done: TerminationFuture,
    dispatcher: Arc<Dispatcher>,
    /// `stopScheduler` is the first registration of a system, so it is the last to run.
    scheduler: Arc<Scheduler>,
    events: Arc<EventStream>,
}

impl TerminationCallbacks {
    pub(crate) fn new(
        dispatcher: Arc<Dispatcher>,
        scheduler: Arc<Scheduler>,
        events: Arc<EventStream>,
    ) -> Arc<Self> {
        Arc::new(TerminationCallbacks {
            registered: Mutex::new(Some(Vec::new())),
            done: Promise::new(),
            dispatcher,
            scheduler,
            events,
        })
    }

    /// `terminationFuture`: completes once every registered callback ran.
    pub(crate) fn done(&self) -> TerminationFuture {
        self.done.clone()
    }

    /// Whether `dispatcher` is the one the callbacks run on, which is shut down after them and not with the others.
    pub(crate) fn shuts_down(&self, dispatcher: &Arc<Dispatcher>) -> bool {
        Arc::ptr_eq(&self.dispatcher, dispatcher)
    }

    /// `add`: the callback runs before all those registered earlier.
    pub(crate) fn add(&self, callback: Callback) -> Result<(), Throwable> {
        let mut registered = self
            .registered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match registered.as_mut() {
            Some(callbacks) => {
                callbacks.push(callback);
                Ok(())
            }
            None => {
                drop(registered);
                Err(Throwable::new(
                    "java.util.concurrent.RejectedExecutionException",
                    Some("ActorSystem already terminated."),
                ))
            }
        }
    }

    /// The provider terminated with `outcome`: the callbacks run one after another on the default dispatcher, then the
    /// scheduler stops and `whenTerminated` gets `outcome`, unless stopping it is interrupted. Only the first call does
    /// anything.
    pub(crate) fn provider_terminated(self: &Arc<Self>, outcome: Outcome) {
        let registered = self
            .registered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(callbacks) = registered else {
            return;
        };
        if callbacks.is_empty() {
            return self.finish(outcome);
        }
        // a refused task runs here instead
        let work = Arc::new(Mutex::new(Some((callbacks, outcome))));
        let this = self.clone();
        let queued = work.clone();
        if self
            .dispatcher
            .run(Box::new(move || this.run(&queued)))
            .is_err()
        {
            self.run(&work);
        }
    }

    fn run(&self, work: &Mutex<Option<(Vec<Callback>, Outcome)>>) {
        let taken = work.lock().unwrap_or_else(PoisonError::into_inner).take();
        let Some((callbacks, outcome)) = taken else {
            return;
        };
        for callback in callbacks.into_iter().rev() {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(callback)) {
                // `andThen` hands it to `reportFailure` of the dispatcher
                let class = "org.apache.pekko.dispatch.Dispatcher";
                report_failure(&self.events, throwable_of(payload), class, class);
            }
        }
        self.finish(outcome);
    }

    fn finish(&self, mut outcome: Outcome) {
        // `stopScheduler` is a termination callback too (`andThen`)
        match self.scheduler.close() {
            Ok(()) => {}
            // `andThen` does not catch it, so the future fails, wrapped by Scala's `Promise.resolve`; nothing is reported
            Err(cause) if cause.is_interruption() => {
                let class = "java.util.concurrent.ExecutionException";
                let boxed = Throwable::new(class, Some("Boxed Exception"));
                outcome = Err(boxed.with_cause(cause));
            }
            // non-fatal: reported, and termination goes on. Fatal ones too until AC-SYS-015 (Pekko leaves them pending)
            Err(cause) => {
                let class = "org.apache.pekko.dispatch.Dispatcher";
                report_failure(&self.events, cause, class, class);
            }
        }
        self.dispatcher.shutdown_for_good();
        self.done.complete(outcome);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::actor_ref::ActorRef;
    use crate::actor::guardian_failure_tests::record_errors;
    use crate::actor::system::ActorSystem;
    use crate::event::{Activity, ErrorEvent};
    use std::time::{Duration, Instant};

    const WAIT: Duration = Duration::from_secs(10);
    const DISPATCHER: &str = "org.apache.pekko.dispatch.Dispatcher";

    fn ended(system: &ActorSystem) {
        system.terminate().wait(WAIT).unwrap().unwrap();
    }

    /// The expected event is what Pekko 2.0.0 prints for case `callbacks-failing` (`andThen` reports to the dispatcher).
    #[test]
    fn a_failing_callback_is_reported_and_the_others_still_run() {
        let system = ActorSystem::create("callbacks-failing").unwrap();
        // not an actor, so it still hears once every actor stopped
        let recorder = record_errors(&system);
        let ran = Arc::new(Mutex::new(Vec::new()));
        let says = |line: u8| {
            let ran = ran.clone();
            move || ran.lock().unwrap().push(line)
        };
        system.register_on_termination(says(1)).unwrap();
        let fails = || crate::actor::fault::throw(Throwable::illegal_state("callback failed"));
        system.register_on_termination(fails).unwrap();
        system.register_on_termination(says(3)).unwrap();
        ended(&system);
        assert_eq!(*ran.lock().unwrap(), [3, 1]);
        let expected =
            format!("{DISPATCHER}|{DISPATCHER}|java.lang.IllegalStateException|callback failed");
        assert_eq!(*recorder.errors.lock().unwrap(), [expected]);
    }

    /// The dispatcher and the scheduler still work while the callbacks run: `stopScheduler` is the last of them.
    #[test]
    fn a_message_scheduled_by_a_callback_is_delivered() {
        let system = ActorSystem::create("callbacks-scheduler").unwrap();
        let recorder = record_errors(&system);
        let (inner, heard) = (system.clone(), recorder.clone());
        system
            .register_on_termination(move || {
                let message = ErrorEvent {
                    cause: Some(Throwable::illegal_state("scheduled").into()),
                    log_source: "callback".to_owned(),
                    log_class: "callback".to_owned(),
                    message: None,
                    activity: Activity::Other,
                };
                let target = ActorRef(heard.clone());
                let delay = Duration::from_millis(1);
                inner
                    .scheduler()
                    .schedule_once(delay, &target, message, None)
                    .unwrap();
                let end = Instant::now() + WAIT / 2;
                while heard.errors.lock().unwrap().is_empty() && Instant::now() < end {
                    std::thread::sleep(delay);
                }
            })
            .unwrap();
        ended(&system);
        assert_eq!(recorder.errors.lock().unwrap().len(), 1, "never delivered");
        let letters = system.dead_letters();
        let late = system
            .scheduler()
            .schedule_once(Duration::ZERO, &letters, "late", None);
        assert!(late.is_err(), "the scheduler stopped");
    }
}
