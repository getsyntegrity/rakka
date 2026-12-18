// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! The extension points of a supervisor strategy ([`SupervisorHooks`]) and the two strategies of Pekko written with them.

use std::sync::Arc;

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::ActorCell;
use crate::actor::failure::Failure;
use crate::actor::props::ActorContext;
use crate::actor::supervision::{
    AllForOneStrategy, ChildRestartStats, Directive, OneForOneStrategy,
};
use crate::dispatch::sysmsg::SystemMessage;

/// `abstract class SupervisorStrategy`, given to
/// [`SupervisorStrategy::custom`](crate::actor::supervision::SupervisorStrategy::custom). The hooks run on the turn of the
/// supervisor, with its [`ActorContext`]; while a failure is handled, `context.sender()` is the failed child. A strategy is
/// shared, so a hook that keeps state uses interior mutability. What a hook returns as an error is a failure of the supervisor.
/// Scala's `super` is a call to a held strategy, [`default_handle_failure`] or [`default_log_failure`]. A strategy that
/// holds a `OneForOneStrategy` does not inherit its `logging_enabled` or class name unless it delegates those methods.
pub trait SupervisorHooks: Send + Sync + 'static {
    /// `decider`: what to do with a child that failed with `cause`.
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure>;

    /// `processFailure`: restart (`restart` is true) or stop; `stats` are those of the failed `child`.
    fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<(), Failure>;

    /// `handleChildTerminated`: `child` has just left `children`. It runs before a restart, creation or termination that
    /// waited for it goes on, and may still create children (not while the supervisor terminates).
    fn handle_child_terminated(
        &self,
        _context: &mut ActorContext,
        _child: &ActorRef,
        _children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        Ok(())
    }

    /// `handleFailure`: true if the failure was handled, false to escalate it, with the very same cause.
    fn handle_failure(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<bool, Failure> {
        default_handle_failure(self, context, child, cause, stats, children)
    }

    /// `loggingEnabled`: whether [`default_log_failure`] publishes.
    fn logging_enabled(&self) -> bool {
        true
    }

    /// `logFailure`.
    fn log_failure(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        cause: &Failure,
        decision: Directive,
    ) -> Result<(), Failure> {
        default_log_failure(self, context, child, cause, decision);
        Ok(())
    }

    /// `getClass.getName`: the class of what [`default_log_failure`] publishes.
    fn strategy_class_name(&self) -> &str {
        "org.apache.pekko.actor.SupervisorStrategy"
    }
}

/// The default `handleFailure`: decide, log, and resume, process the failure or return false to escalate.
pub fn default_handle_failure<S: SupervisorHooks + ?Sized>(
    strategy: &S,
    context: &mut ActorContext,
    child: &ActorRef,
    cause: &Failure,
    stats: &ChildRestartStats,
    children: &SupervisedChildren,
) -> Result<bool, Failure> {
    let decision = strategy.decide(context, cause)?;
    strategy.log_failure(context, child, cause, decision)?;
    match decision {
        Directive::Resume => resume_child(child, cause),
        Directive::Restart => {
            strategy.process_failure(context, true, child, cause, stats, children)?
        }
        Directive::Stop => {
            strategy.process_failure(context, false, child, cause, stats, children)?
        }
        Directive::Escalate => return Ok(false),
    }
    Ok(true)
}

/// The default `logFailure`: nothing for `Escalate` or with logging disabled; a `Warning` for `Resume` and an `Error` for
/// `Restart` and `Stop`, with the failed child as source.
pub fn default_log_failure<S: SupervisorHooks + ?Sized>(
    strategy: &S,
    context: &mut ActorContext,
    child: &ActorRef,
    cause: &Failure,
    decision: Directive,
) {
    if strategy.logging_enabled() && decision != Directive::Escalate {
        context
            .cell
            .log_failure(strategy.strategy_class_name(), child, cause, decision);
    }
}

/// `resumeChild`. Never for a child other than the one that is failing: suspensions and resumptions come in pairs.
pub fn resume_child(child: &ActorRef, cause: &Failure) {
    child.send_system(SystemMessage::Resume {
        cause: Some(cause.clone()),
    });
}

/// `restartChild`. `suspend_first` is false for the child that failed, which has suspended itself, and true for any other:
/// a child restarted without being suspended fails with [`RuntimeError::RestartNotSuspended`](crate::actor::failure::RuntimeError), as in Pekko.
pub fn restart_child(child: &ActorRef, cause: &Failure, suspend_first: bool) {
    if suspend_first {
        child.send_system(SystemMessage::Suspend);
    }
    child.send_system(SystemMessage::Recreate {
        cause: cause.clone(),
    });
}

/// The `children` a hook is given: those of the supervisor at the moment they are asked for.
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

impl SupervisorHooks for OneForOneStrategy {
    fn decide(&self, _: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        Ok((self.decider)(cause))
    }

    fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        if restart
            && stats.request_restart_permission(self.max_nr_of_retries, self.within_time_range)
        {
            restart_child(child, cause, false);
        } else {
            context.stop(child);
        }
        Ok(())
    }

    fn logging_enabled(&self) -> bool {
        self.logging_enabled
    }

    fn strategy_class_name(&self) -> &str {
        "org.apache.pekko.actor.OneForOneStrategy"
    }
}

impl SupervisorHooks for AllForOneStrategy {
    fn decide(&self, _: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        Ok((self.decider)(cause))
    }

    fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Failure,
        _: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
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
        Ok(())
    }

    fn logging_enabled(&self) -> bool {
        self.logging_enabled
    }

    fn strategy_class_name(&self) -> &str {
        "org.apache.pekko.actor.AllForOneStrategy"
    }
}
