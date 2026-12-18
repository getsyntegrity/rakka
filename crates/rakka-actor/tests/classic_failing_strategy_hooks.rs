// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala (Apache-2.0).
//! A hook of a strategy that returns an error fails the supervisor with that very error, as one that throws does in Pekko.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::fmt;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{
    ChildRestartStats, Directive, OneForOneStrategy, SupervisedChildren, SupervisorHooks,
    SupervisorStrategy, default_handle_failure,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hook {
    Decide,
    HandleFailure,
    LogFailure,
    ProcessFailure,
    HandleChildTerminated,
}

/// The error of the hook that fails.
#[derive(Debug, PartialEq)]
struct HookFailed(Hook);
impl fmt::Display for HookFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} failed", self.0)
    }
}
impl std::error::Error for HookFailed {}

/// Stops the failed child, unless one hook fails first.
struct FailsIn(Hook);
impl FailsIn {
    fn reach(&self, hook: Hook) -> Result<(), HookFailed> {
        if self.0 == hook {
            Err(HookFailed(hook))
        } else {
            Ok(())
        }
    }
}
impl SupervisorHooks for FailsIn {
    fn decide(&self, _: &mut ActorContext, _: &Failure) -> Result<Directive, Failure> {
        self.reach(Hook::Decide)?;
        Ok(Directive::Stop)
    }
    fn process_failure(
        &self,
        context: &mut ActorContext,
        _: bool,
        child: &ActorRef,
        _: &Failure,
        _: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        self.reach(Hook::ProcessFailure)?;
        context.stop(child);
        Ok(())
    }
    fn handle_child_terminated(
        &self,
        _: &mut ActorContext,
        _: &ActorRef,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        Ok(self.reach(Hook::HandleChildTerminated)?)
    }
    fn handle_failure(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<bool, Failure> {
        self.reach(Hook::HandleFailure)?;
        default_handle_failure(self, context, child, cause, stats, children)
    }
    fn log_failure(
        &self,
        _: &mut ActorContext,
        _: &ActorRef,
        _: &Failure,
        _: Directive,
    ) -> Result<(), Failure> {
        Ok(self.reach(Hook::LogFailure)?)
    }
}

struct Panics;
impl Actor for Panics {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        panic!("the child fails");
    }
}

struct Supervisor(Hook);
impl Actor for Supervisor {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.actor_of(Props::new(|| Panics)).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        SupervisorStrategy::custom(FailsIn(self.0))
    }
}

/// Reports what the supervisor fails with.
struct Top(Hook, Sender<Failure>);
impl Actor for Top {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let hook = self.0;
        ctx.actor_of(Props::new(move || Supervisor(hook))).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let failed = Mutex::new(self.1.clone());
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            failed.lock().unwrap().send(cause.clone()).unwrap();
            Directive::Stop
        })
        .into()
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

#[test]
fn a_hook_that_returns_an_error_fails_the_supervisor_with_it() {
    for hook in [
        Hook::Decide,
        Hook::HandleFailure,
        Hook::LogFailure,
        Hook::ProcessFailure,
        Hook::HandleChildTerminated,
    ] {
        let system = RunningSystem::create("failing-hooks");
        let (failed, failures) = channel();
        let failed = Mutex::new(failed);
        let top = Props::new(move || Top(hook, failed.lock().unwrap().clone()));
        system.actor_of(top).unwrap();
        let failure = failures
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("{hook:?}: the supervisor did not fail"));
        assert_eq!(failure.downcast_ref(), Some(&HookFailed(hook)));
    }
}
