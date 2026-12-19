// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:57-249, actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:529-640 and actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:220-224 (Apache-2.0).
//! `context.dispatcher` / `system.dispatcher` as an executor of tasks, and the rest of what `ActorContext` tells about its
//! actor. Everything returned here is owned and may be used from any thread.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::caught;
use crate::actor::errors::RejectedExecution;
use crate::actor::failure::{Failure, FailureKind};
use crate::actor::fault::Throwable;
use crate::actor::props::{ActorContext, Props};
use crate::actor::system::ActorSystem;
use crate::dispatch::dispatcher::Dispatcher;
use crate::event::{Activity, ErrorEvent, EventStream};

/// `ExecutionContextExecutor`: runs tasks on the threads of a dispatcher.
#[derive(Clone)]
pub struct ExecutionContext {
    dispatcher: Arc<Dispatcher>,
    events: Arc<EventStream>,
}

impl ExecutionContext {
    pub(crate) fn new(dispatcher: Arc<Dispatcher>, events: Arc<EventStream>) -> Self {
        ExecutionContext { dispatcher, events }
    }

    /// `execute(runnable)`: runs `task` once, on a thread of the dispatcher. A panic of the task is published as an
    /// error of `TaskInvocation`. An executor that refuses the task is `RejectedExecutionException`.
    pub fn execute(&self, task: impl FnOnce() + Send + 'static) -> Result<(), RejectedExecution> {
        let events = self.events.clone();
        let invocation = move || {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(task)) {
                let class = "org.apache.pekko.dispatch.TaskInvocation";
                report_failure(&events, caught(payload), "TaskInvocation", class);
            }
        };
        self.dispatcher
            .run(Box::new(invocation))
            .map_err(|_| RejectedExecution)
    }
}

impl fmt::Debug for ExecutionContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExecutionContext")
    }
}

/// `Error(cause, source, class, cause.getMessage)` of a task a dispatcher ran: the text of a panic is its message.
pub(crate) fn report_failure(events: &EventStream, cause: Failure, source: &str, class: &str) {
    let message = match cause.kind() {
        FailureKind::Panic { message } => message.clone(),
        // until B6: what old code threw has its own `getMessage`
        _ => match cause.downcast_ref::<Throwable>() {
            Some(old) => old.message().map(str::to_owned),
            None => Some(cause.to_string()),
        },
    };
    events.publish_error(ErrorEvent {
        message,
        cause: Some(cause),
        log_source: source.to_owned(),
        log_class: class.to_owned(),
        activity: Activity::RunningTask,
    });
}

impl ActorContext<'_> {
    /// `context.parent`: the supervisor of this actor.
    pub fn parent(&self) -> ActorRef {
        self.cell.parent_ref()
    }

    /// `context.props`: what this actor was made with, deployment applied.
    pub fn props(&self) -> Props {
        self.cell.props()
    }

    /// `context.system`.
    pub fn system(&self) -> ActorSystem {
        ActorSystem(self.cell.system.clone())
    }

    /// `context.dispatcher`: the dispatcher this actor runs on.
    pub fn dispatcher(&self) -> ExecutionContext {
        ExecutionContext::new(self.cell.dispatcher(), self.cell.system.events.clone())
    }
}

impl ActorSystem {
    /// `system.dispatcher`: the default dispatcher.
    pub fn dispatcher(&self) -> ExecutionContext {
        ExecutionContext::new(self.0.dispatcher.clone(), self.0.events.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::cell::ActorCell;
    use crate::dispatch::dispatcher::{Executor, Rejected};
    use crate::dispatch::turn::TurnPolicy;
    use crate::util::clock::NanoClock;
    use std::time::Duration;

    struct Refusing;

    impl Executor for Refusing {
        fn execute(&self, _: Arc<ActorCell>) -> Result<(), Rejected> {
            Err(Rejected)
        }
        fn shutdown(&self) {}
    }

    #[test]
    fn a_task_the_executor_refuses_is_a_rejected_execution() {
        let turns = TurnPolicy::new(1, Duration::ZERO);
        let dispatcher = Dispatcher::with_executor(Arc::new(Refusing), turns, Arc::new(NanoClock));
        let context = ExecutionContext::new(dispatcher, EventStream::new());
        let rejected = context.execute(|| ()).unwrap_err();
        assert_eq!(rejected, RejectedExecution);
        assert_eq!(format!("{context:?}"), "ExecutionContext");
    }
}
