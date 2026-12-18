// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala and actor/src/main/scala/org/apache/pekko/dispatch/Dispatchers.scala (Apache-2.0).
//! Integration: the dispatcher a deployment names. Expected texts are those of Pekko 2.0.0. No component is replaced.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::actor::{ActorError, ActorRef, ErrorClass};
use rakka_actor::config::Config;

const WAIT: Duration = Duration::from_secs(10);

/// Sends the name of the thread its message is processed on.
struct ThreadReporter(Sender<String>);

impl Actor for ThreadReporter {
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or_default();
        let without_number = name.trim_end_matches(|c: char| c.is_ascii_digit());
        self.0.send(without_number.to_owned()).unwrap();
        Ok(Handled::Yes)
    }
}

const DISPATCHERS: &str = r#"
own { executor = thread-pool-executor, thread-pool-executor.fixed-pool-size = 1 }
alias = own
loop = loop2
loop2 = loop
unboxed { mailbox-type = "app.NoSuchMailbox" }
strict { mailbox-requirement = "org.apache.pekko.dispatch.BoundedMessageQueueSemantics" }
strictAlias = strict
fifo { mailbox-type = "org.apache.pekko.dispatch.UnboundedMailbox" }
pekko.actor.deployment."/strict".mailbox = fifo
"#;

/// A system with [`DISPATCHERS`] and the deployments of `deployments` (`path = dispatcher id`).
fn system(deployments: &[(&str, &str)]) -> ActorSystem {
    let mut config = DISPATCHERS.to_owned();
    for (actor, dispatcher) in deployments {
        config += &format!("pekko.actor.deployment.\"/{actor}\".dispatcher = \"{dispatcher}\"\n");
    }
    let config = Config::parse_string(&config).unwrap();
    ActorSystem::create_from_config("disp", config).unwrap()
}

/// Reports its thread, after making the child `c` that does the same.
struct Parent(Sender<String>);

impl Actor for Parent {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let reports = self.0.clone();
        let props = Props::new(move || ThreadReporter(reports.clone()));
        ctx.actor_of_named(props, "c").unwrap().tell("where", None);
        ThreadReporter(self.0.clone()).receive(ctx, msg)
    }
}

#[test]
fn two_dots_are_the_dispatcher_of_the_parent() {
    let system = system(&[("p", "own"), ("p/c", ".."), ("top", "..")]);
    let (reports, reported) = channel();
    let props = Props::new(move || Parent(reports.clone()));
    system.actor_of_named(props, "p").unwrap().tell("go", None);
    let family = [0, 1].map(|_| reported.recv_timeout(WAIT).unwrap());
    let top = thread_of(&system, "top");
    terminate(&system);
    assert_eq!(family, ["disp-own-", "disp-own-"]);
    assert_eq!(top, "disp-pekko.actor.default-dispatcher-");
}

#[test]
fn a_lookup_or_mailbox_failure_of_the_dispatcher_is_a_configuration_problem_of_the_actor() {
    let system = system(&[
        ("looped", "loop"),
        ("unboxed", "unboxed"),
        ("strict", "strictAlias"),
    ]);
    let problems = ["looped", "unboxed", "strict"].map(|name| {
        let error = refusal(&system, name);
        (error.message().to_owned(), error.cause().map(str::to_owned))
    });
    terminate(&system);
    let problem = |name: &str, dispatcher: &str, mailbox: &str, cause: &str| {
        let message = format!(
            "configuration problem while creating [pekko://disp/user/{name}] with dispatcher [{dispatcher}] and mailbox [{mailbox}]"
        );
        (message, Some(cause.to_owned()))
    };
    let default = "pekko.actor.default-mailbox";
    assert_eq!(
        problems,
        [
            problem(
                "looped",
                "loop",
                default,
                "org.apache.pekko.ConfigurationException: Didn't find a concrete dispatcher config after following 20, is there a loop in your config? last looked for id was loop2"
            ),
            problem(
                "unboxed",
                "unboxed",
                default,
                "java.lang.IllegalArgumentException: Cannot instantiate MailboxType [app.NoSuchMailbox], defined in [unboxed], make sure it has a public constructor with [org.apache.pekko.actor.ActorSystem.Settings, com.typesafe.config.Config] parameters"
            ),
            problem(
                "strict",
                "strictAlias",
                "fifo",
                "java.lang.IllegalArgumentException: produced message queue type [class org.apache.pekko.dispatch.UnboundedMailbox$MessageQueue] does not fulfill requirement for dispatcher [strict]. Must be a subclass of [interface org.apache.pekko.dispatch.BoundedMessageQueueSemantics]."
            ),
        ]
    );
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
