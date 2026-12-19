// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/LocalActorRefProviderSpec.scala (Apache-2.0).
//
// "throw suitable exceptions for malformed actor names" (:168-197), through `system.actorOf` on a real system. The `null`
// name (:169) cannot be expressed with `&str` (Q-REF-14; the `compile_fail` examples of `actor_of_named`).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ErrorClass;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;

struct Empty;

impl Actor for Empty {
    fn receive(
        &mut self,
        _context: &mut ActorContext,
        _message: &AnyMessage,
    ) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

fn assert_refused(system: &ActorSystem, name: &str, expected: &str) {
    let error = system
        .actor_of_named(Props::new(|| Empty), name)
        .err()
        .unwrap_or_else(|| panic!("{name:?} was accepted"));
    assert_eq!(error.class(), ErrorClass::InvalidActorName, "{name:?}");
    assert!(error.message().contains(expected), "{name:?}: {error:?}");
}

#[test]
fn throw_suitable_exceptions_for_malformed_actor_names() {
    let system = RunningSystem::create("names");

    assert_refused(&system, "", "empty");
    assert_refused(&system, "$hallo", "not start with `$`");
    for name in ["a%", "%3", "%xx", "%0G", "%gg", "%", "%1t", "a?"] {
        assert_refused(&system, name, "Invalid actor path element");
    }
    assert_refused(&system, "üß", "include only ASCII");

    assert_refused(&system, "he\"llo", "[\"] at position: 2");
    assert_refused(&system, "$hello", "[$] at position: 0");
    assert_refused(&system, "hell>o", "[>] at position: 4");
}

/// Creates a child with an empty name and one with a good name while it stops, and tells what each call said.
struct CreatesWhileStopping(Sender<(ErrorClass, String)>);

impl Actor for CreatesWhileStopping {
    fn receive(
        &mut self,
        _context: &mut ActorContext,
        _message: &AnyMessage,
    ) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }

    fn post_stop(&mut self, context: &mut ActorContext) -> Result<(), Failure> {
        for name in ["", "kid"] {
            let refused = context
                .actor_of_named(Props::new(|| Empty), name)
                .expect_err("a stopping actor creates no child");
            let told = (refused.class(), refused.message().to_owned());
            self.0.send(told).unwrap();
        }
        Ok(())
    }
}

/// `actorOf(props, name)` is `makeChild(.., checkName(name), ..)` (Children.scala:61-62,269-277): the name is refused before
/// `makeChild` looks at whether the actor is terminating.
#[test]
fn an_invalid_name_is_refused_before_the_state_of_the_parent_is_looked_at() {
    let system = RunningSystem::create("names-first");
    let (told, heard) = channel();
    let parent = system
        .actor_of_named(
            Props::new(move || CreatesWhileStopping(told.clone())),
            "parent",
        )
        .unwrap();

    system.stop(&parent);

    let wait = Duration::from_secs(10);
    assert_eq!(
        heard.recv_timeout(wait).unwrap(),
        (
            ErrorClass::InvalidActorName,
            "actor name must not be empty".to_owned()
        )
    );
    assert_eq!(
        heard.recv_timeout(wait).unwrap(),
        (
            ErrorClass::IllegalState,
            "cannot create children while terminating or terminated".to_owned()
        )
    );
}
