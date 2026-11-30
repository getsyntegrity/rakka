// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala and actor/src/main/scala/org/apache/pekko/dispatch/Dispatchers.scala (Apache-2.0).
//! Integration: the dispatcher a deployment names. Expected texts are those of Pekko 2.0.0. No component is replaced.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::actor::{ActorError, ActorRef, ErrorClass};
use rakka_actor::config::Config;

const WAIT: Duration = Duration::from_secs(10);

/// Sends the name of the thread its message is processed on.
struct ThreadReporter(Sender<String>);

impl Actor for ThreadReporter {
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> bool {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or_default();
        let without_number = name.trim_end_matches(|c: char| c.is_ascii_digit());
        self.0.send(without_number.to_owned()).unwrap();
        true
    }
}

/// A system with the dispatcher `own` and the deployments of `deployments` (`name = dispatcher id`).
fn system(deployments: &[(&str, &str)]) -> ActorSystem {
    let mut config =
        "own { executor = thread-pool-executor, thread-pool-executor.fixed-pool-size = 1 }\n\
        alias = own\nloop = loop2\nloop2 = loop\n"
            .to_owned();
    for (actor, dispatcher) in deployments {
        config += &format!("pekko.actor.deployment.\"/{actor}\".dispatcher = {dispatcher}\n");
    }
    let config = Config::parse_string(&config).unwrap();
    ActorSystem::create_from_config("disp", config).unwrap()
}

fn terminate(system: &ActorSystem) {
    system.terminate().wait(WAIT).unwrap().unwrap();
}

fn thread_of(system: &ActorSystem, name: &str) -> String {
    let (reports, reported) = channel();
    let props = Props::new(move || ThreadReporter(reports.clone()));
    let actor: ActorRef = system.actor_of_named(props, name).unwrap();
    actor.tell("where", None);
    reported.recv_timeout(WAIT).unwrap()
}

fn refusal(system: &ActorSystem, name: &str) -> ActorError {
    let (reports, _) = channel();
    let props = Props::new(move || ThreadReporter(reports.clone()));
    system.actor_of_named(props, name).unwrap_err()
}

#[test]
fn a_deployed_actor_runs_on_the_dispatcher_the_deployment_names() {
    let system = system(&[("a", "own"), ("b", "alias")]);
    let threads = ["a", "b", "plain"].map(|name| thread_of(&system, name));
    terminate(&system);
    assert_eq!(
        threads,
        [
            "disp-own-",
            "disp-own-",
            "disp-pekko.actor.default-dispatcher-"
        ]
    );
}

#[test]
fn a_dispatcher_that_is_not_configured_refuses_the_actor_and_frees_its_name() {
    let system = system(&[("missing", "nowhere")]);
    let refusals = [refusal(&system, "missing"), refusal(&system, "missing")];
    terminate(&system);
    for error in refusals {
        assert_eq!(error.class(), ErrorClass::Configuration);
        assert_eq!(
            error.message(),
            "Dispatcher [nowhere] not configured for path pekko://disp/user/missing"
        );
        assert_eq!(error.cause(), None);
    }
}

#[test]
fn a_dispatcher_that_cannot_be_looked_up_is_a_configuration_problem_of_the_actor() {
    let system = system(&[("looped", "loop")]);
    let error = refusal(&system, "looped");
    terminate(&system);
    assert_eq!(
        error.message(),
        "configuration problem while creating [pekko://disp/user/looped] with dispatcher [loop] and mailbox [pekko.actor.default-mailbox]"
    );
    assert_eq!(
        error.cause(),
        Some(
            "org.apache.pekko.ConfigurationException: Didn't find a concrete dispatcher config after following 20, is there a loop in your config? last looked for id was loop2"
        )
    );
}
