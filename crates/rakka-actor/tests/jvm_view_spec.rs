// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! The part of the JVM view of the oracle harness that no recording reaches.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;

use common::RunningSystem;
use jvm_view::{Jvm, Thrown};

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, ActorIdentity, AnyMessage, Handled, Props};
use rakka_actor::event::{Activity, Channel, ErrorEvent, WarningEvent};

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

/// `logFailure` matches by subtype: a declared subclass of either class is treated like the class itself.
#[test]
fn subclasses_of_the_initialization_and_invocation_exceptions_are_looked_through() {
    let of = |superclass: &str, message: &str| {
        Thrown::new("a.Sub", Some(message)).with_superclasses([superclass])
    };
    let logged = |thrown: Thrown| {
        jvm_view::warning_message(&WarningEvent {
            log_source: String::new(),
            log_class: String::new(),
            message: None,
            cause: Some(thrown.raised()),
        })
    };
    let inner = of("java.lang.reflect.InvocationTargetException", "wrapper")
        .with_cause(Thrown::illegal_state("target"));
    let init = "org.apache.pekko.actor.ActorInitializationException";
    assert_eq!(
        logged(of(init, "outer").with_cause(inner)).as_deref(),
        Some("target")
    );
    let unrelated = of("java.lang.Exception", "outer").with_cause(of(init, "cause"));
    assert_eq!(logged(unrelated).as_deref(), Some("outer"));
}

#[test]
fn the_text_of_a_panic_without_a_message_is_that_of_a_runtime_exception() {
    for (text, expected) in [
        ("panic", "java.lang.RuntimeException"),
        ("panic: boom", "java.lang.RuntimeException: boom"),
        ("panic: a.b.Broken: boom", "a.b.Broken: boom"),
        ("a.b.Broken: boom", "a.b.Broken: boom"),
    ] {
        assert_eq!(jvm_view::cause_text(text), expected);
    }
}

/// Fails on any message, and again in `pre_restart`.
struct FailsTwice;
impl Actor for FailsTwice {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Err(Thrown::illegal_state("hook").raised())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Err(Thrown::illegal_state("message").raised())
    }
}

/// Passes on the text of every failed `pre_restart`.
struct Reports(Sender<String>);
impl Actor for Reports {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(event) = msg.downcast_ref::<ErrorEvent>()
            && matches!(event.activity, Activity::PreRestart)
        {
            self.0.send(jvm_view::cause(event).to_string())?;
        }
        Ok(Handled::Yes)
    }
}

/// `PreRestartException` names the class of the message: no recording has an `ActorIdentity` or a type of the user (Q-CELL-6).
#[test]
fn a_failed_pre_restart_names_the_message_by_the_class_it_has_in_pekko() {
    let system = RunningSystem::create("message-names");
    let (text, texts) = channel();
    let reports = system
        .actor_of(Props::new(move || Reports(text.clone())))
        .unwrap();
    system.event_stream().subscribe(&reports, Channel::Error);
    let child = system.actor_of(Props::new(|| FailsTwice)).unwrap();
    let identity = ActorIdentity {
        correlation_id: Arc::new(1_u8),
        actor_ref: None,
    };
    let messages: [(AnyMessage, &str); 3] = [
        (Arc::new("text"), "java.lang.String"),
        (Arc::new(identity), "org.apache.pekko.actor.ActorIdentity"),
        (Arc::new(1_u8), "?"),
    ];
    for (message, class) in messages {
        child.tell_any(message, None);
        let text = texts.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(text.ends_with(&format!(", class {class})")), "{text}");
    }
}
