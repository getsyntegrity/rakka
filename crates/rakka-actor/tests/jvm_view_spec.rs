// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! The part of the JVM view of the oracle harness that no recording reaches.

#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;

use jvm_view::{Jvm, Thrown};

/// `Logging.stackTraceFor` (`Logging.scala:1165-1167`); `ActorKilledException` is `NoStackTrace` (`Actor.scala:177`).
#[test]
fn a_no_stack_trace_exception_is_named_with_its_message_and_any_other_adds_nothing() {
    let killed = "org.apache.pekko.actor.ActorKilledException";
    assert_eq!(
        jvm_view::stack_trace_text(&Jvm::from(&Thrown::new(killed, Some("Kill")))),
        format!(" ({killed}: Kill)")
    );
    let silent =
        Thrown::new("a.Quiet", None).with_superclasses(["scala.util.control.NoStackTrace"]);
    assert_eq!(
        jvm_view::stack_trace_text(&Jvm::from(&silent)),
        " (a.Quiet: null)"
    );
    assert_eq!(
        jvm_view::stack_trace_text(&Jvm::from(&Thrown::illegal_state("boom"))),
        ""
    );
}
