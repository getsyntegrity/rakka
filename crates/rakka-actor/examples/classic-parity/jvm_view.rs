// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala, actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala and actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! The texts of Pekko that name a failure, written from the public values of an event. Only the oracle harness and the tests that compare
//! with Pekko use them: the runtime does not know them (Q-X-64).

use rakka_actor::actor::fault::Throwable;
use rakka_actor::actor::supervision::Directive;
use rakka_actor::event::{Activity, ErrorEvent};

/// `Logging.stackTraceFor` for a `NoStackTrace` exception: its class and message. The other form is a JVM stack trace, which a failure
/// here does not have: nothing is appended (Q-SUP-14).
pub fn stack_trace_text(failure: &Throwable) -> String {
    if !failure.is_a("scala.util.control.NoStackTrace") {
        return String::new();
    }
    let message = failure.message().unwrap_or("null");
    format!(" ({}: {message})", failure.class())
}

/// The message Pekko publishes for `event`.
pub fn message(event: &ErrorEvent) -> Option<String> {
    let cause = &event.cause;
    Some(match &event.activity {
        Activity::Sending if cause.is_a("java.lang.InterruptedException") => {
            "interrupted during message send".to_owned()
        }
        // the report of a `NoStackTrace` repeats its message
        Activity::Sending if cause.is_a("scala.util.control.NoStackTrace") => {
            let said = cause.message().unwrap_or("null");
            format!("swallowing exception during message send: {said}")
        }
        Activity::EmergencyStop { failure } => format!(
            "emergency stop: exception in failure handling for class {}{}",
            failure.class(),
            stack_trace_text(failure)
        ),
        Activity::ResumeIntoRestart { failure } => {
            format!("changing Resume into Restart after {failure}")
        }
        Activity::IntoCreate { directive, failure } => {
            let directive = match directive {
                Directive::Restart => "Recreate",
                _ => "Resume",
            };
            let failure = failure
                .as_ref()
                .map_or("null".to_owned(), ToString::to_string);
            format!("changing {directive} into Create after {failure}")
        }
        _ => return event.message.clone(),
    })
}
