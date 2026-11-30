// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! `processFailure` of the two strategies of Pekko, with `resumeChild` and `restartChild`.

use std::sync::Arc;

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::ActorCell;
use crate::actor::fault::Throwable;
use crate::actor::props::ActorContext;
use crate::actor::supervision::{AllForOneStrategy, ChildRestartStats, OneForOneStrategy};
use crate::dispatch::sysmsg::SystemMessage;

/// `resumeChild`. Never for a child other than the one that is failing: suspensions and resumptions come in pairs.
pub fn resume_child(child: &ActorRef, cause: &Throwable) {
    child.send_system(SystemMessage::Resume {
        cause: Some(cause.clone()),
    });
}

/// `restartChild`. `suspend_first` is false for the child that failed, which has suspended itself, and true for any other.
pub fn restart_child(child: &ActorRef, cause: &Throwable, suspend_first: bool) {
    if suspend_first {
        child.send_system(SystemMessage::Suspend);
    }
    child.send_system(SystemMessage::Recreate {
        cause: cause.clone(),
    });
}

/// The `children` a strategy is given: those of the supervisor at the moment they are asked for.
pub struct SupervisedChildren {
    pub(crate) cell: Arc<ActorCell>,
}

impl SupervisedChildren {
    /// The references of the children.
    pub fn refs(&self) -> Vec<ActorRef> {
        self.cell.children()
    }

    /// The restart statistics of the children, in the order of [`refs`](Self::refs).
    pub fn stats(&self) -> Vec<ChildRestartStats> {
        self.refs()
            .iter()
            .map(|child| self.cell.restart_stats_of(child))
            .collect()
    }
}

impl OneForOneStrategy {
    pub(crate) fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Throwable,
        stats: &ChildRestartStats,
        _: &SupervisedChildren,
    ) {
        if restart
            && stats.request_restart_permission(self.max_nr_of_retries, self.within_time_range)
        {
            restart_child(child, cause, false);
        } else {
            context.stop(child);
        }
    }
}

impl AllForOneStrategy {
    pub(crate) fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Throwable,
        _: &ChildRestartStats,
        children: &SupervisedChildren,
    ) {
        let affected = children.stats();
        // `children.forall(_.requestRestartPermission(...))` short-circuits at the first refusal
        let granted = restart
            && affected.iter().all(|stats| {
                stats.request_restart_permission(self.max_nr_of_retries, self.within_time_range)
            });
        for stats in &affected {
            if granted {
                restart_child(stats.child(), cause, stats.child() != child);
            } else {
                context.stop(stats.child());
            }
        }
    }
}
