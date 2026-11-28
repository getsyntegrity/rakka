// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/ReceiveTimeout.scala and actor/src/main/scala/org/apache/pekko/actor/Actor.scala (Apache-2.0).
//! `context.setReceiveTimeout` and the `ReceiveTimeout` message.
//!
//! `Identify` is the only message that does not restart the wait: marking a message of the user `NotInfluenceReceiveTimeout` is open
//! (Q-CELL-12, proposed). Pekko also counts the changes of the setting (`State.version`), which only matters once user code can run on
//! a message that does not restart the wait; it comes with that mark.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use crate::actor::cell::ActorCell;
use crate::actor::fault::Throwable;
use crate::actor::props::{ActorContext, AnyMessage, Identify};
use crate::actor::scheduler::Cancellable;

/// `org.apache.pekko.actor.ReceiveTimeout`: delivered to `receive`, with no sender, once the actor has been idle for `timeout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReceiveTimeout {
    /// The duration that was configured when the timer was started.
    pub timeout: Duration,
}

/// `isNotInfluenceReceiveTimeout`, negated: whether processing `message` restarts the wait.
pub(crate) fn influences_receive_timeout(message: &AnyMessage) -> bool {
    !message.is::<Identify>()
}

/// `ReceiveTimeout.State`: what a cell remembers of its receive timeout. It outlives restarts, and only the actor's turns change it.
#[derive(Default)]
pub(crate) struct ReceiveTimer(Mutex<TimerState>);

#[derive(Default)]
struct TimerState {
    /// `None` is `Duration.Undefined` (and `Duration.Inf`): no timeout.
    timeout: Option<Duration>,
    /// The send that waits, if one was scheduled and not cancelled.
    task: Option<Cancellable>,
}

impl TimerState {
    /// `cancelReceiveTimeoutTask`.
    fn cancel_task(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel(); // the message it drops is the runtime's own `ReceiveTimeout`
        }
    }
}

impl ReceiveTimer {
    fn state(&self) -> MutexGuard<'_, TimerState> {
        self.0.lock().expect("no code of the user runs under it")
    }

    /// `cancelReceiveTimeout` and `cancelReceiveTimeoutTask`, of an actor that stops or is created again.
    pub(crate) fn turn_off(&self) {
        let mut state = self.state();
        state.timeout = None;
        state.cancel_task();
    }

    /// `cancelReceiveTimeoutIfNeeded`: before a message that restarts the wait is processed.
    pub(crate) fn message_starts(&self, influences: bool) {
        if influences {
            self.state().cancel_task();
        }
    }
}

impl ActorCell {
    /// `checkReceiveTimeout`: starts the wait if `reschedule` or if none is under way, and drops it when there is no timeout.
    /// `Err` is what the scheduler throws: for a duration beyond what it holds, or once the system has stopped it.
    pub(crate) fn check_receive_timeout(&self, reschedule: bool) -> Result<(), Throwable> {
        let mut state = self.receive_timer.state();
        let Some(timeout) = state.timeout else {
            state.cancel_task();
            return Ok(());
        };
        if !reschedule && state.task.is_some() {
            return Ok(());
        }
        state.cancel_task();
        let message = ReceiveTimeout { timeout };
        let task = self
            .system
            .scheduler
            .schedule_once(timeout, &self.self_ref(), message, None)
            .map_err(|refused| {
                Throwable::new(refused.class().java_name(), Some(refused.message()))
            })?;
        state.task = Some(task);
        Ok(())
    }
}

impl ActorContext<'_> {
    /// `context.setReceiveTimeout`: a [`ReceiveTimeout`] is sent to this actor each time it has been idle for `timeout`, rounded up to
    /// the scheduler's tick. `None` turns it off (`Duration.Undefined`). The setting outlives restarts. A `ReceiveTimeout` already in
    /// the mailbox when the setting changes is still delivered.
    ///
    /// A duration the scheduler refuses (more than `Int.MaxValue` ticks) fails the creation or the restart that set it; set while
    /// processing a message it schedules nothing, ends the turn and is reported as an uncaught error.
    pub fn set_receive_timeout(&mut self, timeout: Option<Duration>) {
        // only the setting: the cell schedules once the callback that set it is over
        self.cell.receive_timer.state().timeout = timeout;
    }

    /// `context.receiveTimeout`.
    pub fn receive_timeout(&self) -> Option<Duration> {
        self.cell.receive_timer.state().timeout
    }
}
