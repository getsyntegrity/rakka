// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:1335-1368 (Apache-2.0).
//! `TerminationCallbacks`: what runs between the provider's termination and `whenTerminated`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError};

use crate::actor::cell::throwable_of;
use crate::actor::fault::Throwable;
use crate::actor::scheduler::Scheduler;
use crate::actor::system::{Promise, TerminationFuture};
use crate::dispatch::Terminated;
use crate::dispatch::dispatcher::Dispatcher;
use crate::event::{ErrorEvent, EventStream};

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
    /// scheduler stops and `whenTerminated` gets `outcome`. Only the first call does anything.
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
        // the pool drains what it accepted even after its shutdown; a refused task runs here instead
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
                self.report_failure(throwable_of(payload));
            }
        }
        self.finish(outcome);
    }

    /// `MessageDispatcher.reportFailure`.
    fn report_failure(&self, cause: Throwable) {
        let class = "org.apache.pekko.dispatch.Dispatcher";
        self.events.publish_error(ErrorEvent {
            message: cause.message().map(str::to_owned),
            cause,
            log_source: class.to_owned(),
            log_class: class.to_owned(),
        });
    }

    fn finish(&self, outcome: Outcome) {
        self.scheduler.close();
        self.done.complete(outcome);
    }
}
