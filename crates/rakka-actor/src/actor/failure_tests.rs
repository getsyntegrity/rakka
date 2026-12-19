// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! Unit tests of `Failure` and of the long chains only its private fields can build. No `ActorSystem`.

use std::any::TypeId;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use super::*;
use crate::actor::actor_ref::InternalActorRef;
use crate::actor::props::AnyMessage;
use crate::actor::{ActorPath, Address};
use crate::dispatch::sysmsg::SystemMessage;

/// A user error with a source of its own.
#[derive(Debug)]
struct Layer(&'static str, Option<Box<dyn Error + Send + Sync>>);
impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl Error for Layer {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.1.as_deref().map(|below| below as _)
    }
}

/// A reference with a real path, so formatting it cannot panic.
struct NamedRef(ActorPath);
impl InternalActorRef for NamedRef {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, _: AnyMessage, _: Option<ActorRef>) {}
    fn send_system(&self, _: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

fn named(name: &str) -> ActorRef {
    let path = ActorPath::root(Address::local("pekko", "failures")).new_child(name, 0);
    ActorRef(Arc::new(NamedRef(path)))
}

fn layered(text: &'static str) -> Layer {
    Layer(text, Some(Box::new(fmt::Error)))
}

fn raise() -> Result<(), Failure> {
    Err(layered("wrapper"))?;
    Ok(())
}

fn initialization(cause: Failure, phase: InitializationPhase) -> Failure {
    let kind = FailureKind::Initialization {
        actor: named("a"),
        phase,
        cause,
    };
    Failure::with(kind, None)
}

fn source_text(error: &dyn Error) -> Option<String> {
    error.source().map(ToString::to_string)
}

#[test]
fn a_user_error_entering_with_question_mark_is_recoverable_and_found_by_its_exact_type() {
    let failure = raise().unwrap_err();
    assert!(matches!(failure.kind(), FailureKind::Recoverable));
    assert!(failure.downcast_ref::<Layer>().is_some());
    assert!(failure.downcast_ref::<fmt::Error>().is_none());
}

#[test]
fn unrecoverable_keeps_the_typed_error_where_the_same_type_through_question_mark_is_recoverable() {
    let declared = Failure::unrecoverable(layered("x"));
    assert!(matches!(declared.kind(), FailureKind::Unrecoverable));
    assert!(declared.downcast_ref::<Layer>().is_some());
    assert!(matches!(
        Failure::from(layered("x")).kind(),
        FailureKind::Recoverable
    ));
}

#[test]
fn a_boxed_error_keeps_its_type() {
    let failure = Failure::from_boxed(Box::new(layered("boxed")));
    assert!(failure.downcast_ref::<Layer>().is_some());
}

#[test]
fn a_clone_is_the_same_failure_and_two_failures_from_equal_errors_are_not() {
    let failure = Failure::from(fmt::Error);
    assert!(failure.is_same(&failure.clone()));
    assert!(!failure.is_same(&Failure::from(fmt::Error)));
}

#[test]
fn as_error_follows_the_source_of_the_user_error_and_the_cause_of_an_initialization() {
    let failure = raise().unwrap_err();
    assert_eq!(
        source_text(failure.as_error()),
        Some(fmt::Error.to_string())
    );
    let failure = initialization(
        Failure::from(layered("cause")),
        InitializationPhase::Creation,
    );
    assert_eq!(source_text(failure.as_error()).as_deref(), Some("cause"));
}

#[test]
fn display_is_the_user_error_text_and_a_kind_without_one_has_its_own_text_without_jvm_names() {
    assert_eq!(raise().unwrap_err().to_string(), "wrapper");
    let dead = Failure::with(
        FailureKind::DeathPact {
            dead: named("dead"),
        },
        None,
    )
    .to_string();
    assert!(dead.contains("/dead"), "{dead}");
    for text in [Failure::with(FailureKind::Killed, None).to_string(), dead] {
        assert!(
            !text.contains("java") && !text.contains("Exception"),
            "{text}"
        );
    }
}

#[test]
fn a_message_type_tells_two_types_apart() {
    let message = MessageType(TypeId::of::<String>());
    assert!(message.is::<String>() && !message.is::<u8>());
}

#[test]
fn failure_converts_into_a_boxed_error_keeping_its_text_and_source() {
    let boxed: Box<dyn Error + Send + Sync> = raise().unwrap_err().into();
    assert_eq!(boxed.to_string(), "wrapper");
    assert_eq!(source_text(&*boxed), Some(fmt::Error.to_string()));
}

/// A helper of the user that returns `Box<dyn Error>` must not turn a declared kind into `Recoverable`.
#[test]
fn a_failure_that_comes_back_from_a_box_is_the_same_failure() {
    let failure = Failure::unrecoverable(layered("declared"));
    let boxed: Box<dyn Error + Send + Sync> = failure.clone().into();
    let back = Failure::from_boxed(boxed);
    assert!(back.is_same(&failure));
    assert!(matches!(back.kind(), FailureKind::Unrecoverable));
    assert!(back.downcast_ref::<Layer>().is_some());
}

#[test]
fn a_failure_is_one_word_and_shareable() {
    const fn shareable<T: Send + Sync + 'static>() {}
    shareable::<Failure>();
    let word = size_of::<usize>();
    assert_eq!(size_of::<Result<(), Failure>>(), word);
    assert_eq!(size_of::<Option<Failure>>(), word);
}

const CHILD: &str = "RAKKA_FAILURE_CHAIN";
const LINKS: usize = 100_000;

/// A stack overflow aborts the process, so the scenario runs on a 128 KiB stack in a child: this test binary again.
fn in_a_child_on_a_small_stack(test: &str, scenario: fn()) {
    if std::env::var_os(CHILD).is_none() {
        let test = format!("actor::failure::failure_tests::{test}");
        let child = std::process::Command::new(std::env::current_exe().unwrap());
        let output = { child }
            .args(["--exact", &test])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        return assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
    std::thread::Builder::new()
        .stack_size(128 << 10)
        .spawn(scenario)
        .unwrap()
        .join()
        .unwrap();
}

/// `LINKS` initializations, each caused by the next (`by_original`: each the original failure of the next).
fn initialization_chain(by_original: bool) -> Failure {
    let (actor, mut chain) = (named("chain"), Failure::with(FailureKind::Killed, None));
    for _ in 1..LINKS {
        let (phase, cause) = match by_original {
            true => (
                InitializationPhase::PreRestart {
                    original: chain,
                    message: None,
                },
                Failure::from(fmt::Error),
            ),
            false => (InitializationPhase::Creation, chain),
        };
        chain = Failure::with(
            FailureKind::Initialization {
                actor: actor.clone(),
                phase,
                cause,
            },
            None,
        );
    }
    chain
}

#[test]
fn a_very_long_chain_of_initialization_causes_is_dropped() {
    in_a_child_on_a_small_stack(
        "a_very_long_chain_of_initialization_causes_is_dropped",
        || {
            drop(initialization_chain(false));
        },
    );
}

#[test]
fn a_very_long_chain_of_original_failures_is_dropped() {
    in_a_child_on_a_small_stack("a_very_long_chain_of_original_failures_is_dropped", || {
        drop(initialization_chain(true));
    });
}

#[test]
fn a_very_long_chain_of_causes_is_shown_and_walked_without_a_frame_per_link() {
    in_a_child_on_a_small_stack(
        "a_very_long_chain_of_causes_is_shown_and_walked_without_a_frame_per_link",
        || {
            let chain = initialization_chain(false);
            assert!(
                chain.to_string().ends_with("failed to initialize")
                    && format!("{chain:?}").len() < 200
            );
            let (mut walked, mut link) = (0, chain.as_error() as &dyn Error);
            while let Some(cause) = link.source() {
                (walked, link) = (walked + 1, cause);
            }
            assert_eq!(walked, LINKS - 1);
        },
    );
}

/// A panic payload that panics when it is dropped, as a user `Drop` can raise.
struct Explodes;
impl Drop for Explodes {
    fn drop(&mut self) {
        std::panic::resume_unwind(Box::new("the payload of a drop"));
    }
}

/// A user error that panics with it when it is dropped.
#[derive(Debug)]
struct PanicsTwice;
impl fmt::Display for PanicsTwice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("panics twice")
    }
}
impl Error for PanicsTwice {}
impl Drop for PanicsTwice {
    fn drop(&mut self) {
        std::panic::resume_unwind(Box::new(Explodes));
    }
}

/// An error that tells when it is released.
#[derive(Debug)]
struct Released(std::sync::mpsc::Sender<()>);
impl fmt::Display for Released {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("released")
    }
}
impl Error for Released {}
impl Drop for Released {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

#[test]
fn a_drop_whose_panic_payload_panics_too_does_not_keep_later_failures_of_the_thread() {
    let (release, released) = std::sync::mpsc::channel();
    let first = Failure::from(PanicsTwice);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(first)));
    drop(Failure::from(Released(release)));
    assert!(released.try_recv().is_ok(), "the second failure was kept");
}
