// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! Unit tests of `Failure`: the type of the user error, what each level prints and the layout. No `ActorSystem`.

use std::any::TypeId;
use std::error::Error;
use std::fmt;
use std::mem::size_of;
use std::sync::Arc;

use super::*;
use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::props::AnyMessage;
use crate::actor::{ActorPath, Address};
use crate::dispatch::sysmsg::SystemMessage;

#[derive(Debug)]
struct Boom(&'static str);
impl fmt::Display for Boom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl Error for Boom {}

/// An error with a source of its own.
#[derive(Debug)]
struct Wrapper(Boom);
impl fmt::Display for Wrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("wrapper")
    }
}
impl Error for Wrapper {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

/// A reference with a real path that does nothing.
struct NamedRef(ActorPath);
impl InternalActorRef for NamedRef {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, _msg: AnyMessage, _sender: Option<ActorRef>) {}
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

fn named(name: &str) -> ActorRef {
    ActorRef(Arc::new(NamedRef(ActorPath::root(Address::local("pekko", "failures")).new_child(name, 0))))
}

fn raise_wrapper() -> Result<(), Failure> {
    Err(Wrapper(Boom("inner")))?;
    Ok(())
}

#[test]
fn a_user_error_entering_with_question_mark_is_recoverable_and_found_by_its_exact_type() {
    let failure = raise_wrapper().unwrap_err();
    assert!(matches!(failure.kind(), FailureKind::Recoverable));
    assert!(failure.downcast_ref::<Wrapper>().is_some());
    assert!(failure.downcast_ref::<Boom>().is_none());
}

#[test]
fn unrecoverable_keeps_the_typed_error_where_the_same_type_through_question_mark_is_recoverable() {
    let declared = Failure::unrecoverable(Boom("fatal"));
    assert!(matches!(declared.kind(), FailureKind::Unrecoverable));
    assert!(declared.downcast_ref::<Boom>().is_some());
    assert!(matches!(Failure::from(Boom("fatal")).kind(), FailureKind::Recoverable));
}

#[test]
fn a_boxed_error_keeps_its_type() {
    let failure = Failure::from_boxed(Box::new(Boom("boxed")));
    assert!(matches!(failure.kind(), FailureKind::Recoverable));
    assert!(failure.downcast_ref::<Boom>().is_some());
}

#[test]
fn a_clone_is_the_same_failure_and_two_failures_from_equal_errors_are_not() {
    let failure = Failure::from(Boom("same"));
    assert!(failure.is_same(&failure.clone()));
    assert!(!failure.is_same(&Failure::from(Boom("same"))));
}

#[test]
fn as_error_follows_the_source_of_the_user_error_and_the_cause_of_an_initialization() {
    let source = raise_wrapper().unwrap_err().as_error().source().map(ToString::to_string);
    assert_eq!(source.as_deref(), Some("inner"));
    let cause = Failure::from(Boom("cause"));
    let kind = FailureKind::Initialization { actor: named("a"), phase: InitializationPhase::Creation, cause };
    let initialization = Failure::with(kind, None);
    assert_eq!(initialization.as_error().source().map(ToString::to_string).as_deref(), Some("cause"));
}

#[test]
fn display_is_the_user_error_text_and_a_kind_without_one_has_its_own_text_without_jvm_names() {
    assert_eq!(raise_wrapper().unwrap_err().to_string(), "wrapper");
    let dead = Failure::with(FailureKind::DeathPact { dead: named("dead") }, None).to_string();
    assert!(dead.contains("/dead"), "{dead}");
    for text in [Failure::with(FailureKind::Killed, None).to_string(), dead] {
        assert!(!text.contains("java") && !text.contains("Exception"), "{text}");
    }
}

#[test]
fn a_message_type_tells_two_types_apart() {
    let message = MessageType(TypeId::of::<String>());
    assert!(message.is::<String>() && !message.is::<u8>());
}

#[test]
fn failure_converts_into_a_boxed_error_keeping_its_text_and_source() {
    let boxed: Box<dyn Error + Send + Sync> = raise_wrapper().unwrap_err().into();
    assert_eq!(boxed.to_string(), "wrapper");
    assert_eq!(boxed.source().map(ToString::to_string).as_deref(), Some("inner"));
}

#[test]
fn a_failure_is_one_word_and_shareable() {
    const fn shareable<T: Send + Sync + 'static>() {}
    shareable::<Failure>();
    let word = size_of::<usize>();
    assert_eq!([size_of::<Failure>(), size_of::<Result<(), Failure>>(), size_of::<Option<Failure>>()], [word; 3]);
}
