// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala (Apache-2.0).
//! The dispatcher a deployment asks for (`LocalActorRefProvider.actorOf`).

use std::sync::Arc;

use crate::actor::deploy::Deploy;
use crate::actor::system::{ActorSystem, SystemInner};
use crate::config::Config;
use crate::dispatch::dispatcher::Dispatcher;
use crate::dispatch::dispatchers::{DispatcherError, Found};
use crate::dispatch::queue_semantics::MessageQueueSemantics;

/// The dispatcher of an actor about to be made, and what it requires of the actor's mailbox.
pub(crate) struct Selected {
    pub(crate) dispatcher: Arc<Dispatcher>,
    pub(crate) mailbox_requirement: Option<MessageQueueSemantics>,
}

/// `props.dispatcher` once the deployment is applied: what the deployment says wins over what the props carry.
/// `None` is the default dispatcher.
pub(crate) fn dispatcher_id(
    deploy: Option<&Deploy>,
    carried: Option<Arc<str>>,
) -> Option<Arc<str>> {
    let given = deploy.map(Deploy::dispatcher).filter(|id| !id.is_empty());
    given.map(Arc::from).or(carried)
}

/// The dispatcher `id` names in `system`. One made now is shut down when the system terminates.
pub(crate) fn select_dispatcher(
    system: &Arc<SystemInner>,
    id: Option<&str>,
) -> Result<Selected, DispatcherError> {
    let default = || Selected {
        dispatcher: system.dispatcher.clone(),
        mailbox_requirement: system.settings.mailbox_requirement,
    };
    let Some(id) = id else {
        return Ok(default());
    };
    // a system made without a configuration has the dispatchers of the reference
    let reference;
    let config = match system.config_settings.get() {
        Some(settings) => settings.config(),
        None => {
            reference = Config::default_reference();
            &reference
        }
    };
    let clock = system.dispatcher.shared_clock();
    let found = system.dispatchers.lookup(config, &system.name, clock, id)?;
    let Found::Configured {
        configured,
        made_now,
    } = found
    else {
        return Ok(default());
    };
    if made_now {
        let pool = configured.dispatcher.clone();
        // refused only once the system terminated, when no actor can be made any more
        let registered =
            ActorSystem(system.clone()).register_on_termination(move || pool.shutdown());
        if registered.is_err() {
            configured.dispatcher.shutdown();
        }
    }
    Ok(Selected {
        dispatcher: configured.dispatcher.clone(),
        mailbox_requirement: configured.mailbox_requirement,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::actor::ActorError;
    use crate::actor::props::{Actor, Props};
    use crate::dispatch::dispatcher::spawn_faults;

    struct Idle;
    impl Actor for Idle {}

    const CONFIG: &str = r#"
own { executor = thread-pool-executor, thread-pool-executor.fixed-pool-size = 1 }
alias = own
"a\u0000b" { executor = thread-pool-executor, thread-pool-executor.fixed-pool-size = 1 }
pekko.actor.deployment."/a".dispatcher = own
pekko.actor.deployment."/n".dispatcher = "a\u0000b"
"#;

    fn system() -> ActorSystem {
        let config = Config::parse_string(CONFIG).unwrap();
        ActorSystem::create_from_config("pools", config).unwrap()
    }

    fn terminate(system: &ActorSystem) {
        let ended = system.terminate().wait(Duration::from_secs(10));
        ended.unwrap().unwrap();
    }

    fn assert_problem(error: &ActorError, actor: &str, dispatcher: &str, cause: &str) {
        let message = format!(
            "configuration problem while creating [pekko://pools/user/{actor}] with dispatcher [{dispatcher}] and mailbox [pekko.actor.default-mailbox]"
        );
        assert_eq!(error.message(), message);
        let cause = format!("org.apache.pekko.ConfigurationException: {cause}");
        assert_eq!(error.cause(), Some(cause.as_str()));
    }

    #[test]
    fn a_dispatcher_whose_threads_cannot_be_created_refuses_the_actor_and_frees_its_name() {
        let system = system();
        spawn_faults::allow(Some(0));
        let refused = system.actor_of_named(Props::new(|| Idle), "a");
        spawn_faults::allow(None);
        let cause = "cannot create the threads of dispatcher [own]: no more threads";
        assert_problem(&refused.unwrap_err(), "a", "own", cause);
        system.actor_of_named(Props::new(|| Idle), "a").unwrap();
        terminate(&system);
    }

    #[test]
    fn a_dispatcher_id_that_cannot_name_a_thread_refuses_the_actor() {
        let system = system();
        let refused = system.actor_of_named(Props::new(|| Idle), "n");
        let cause = "the id of dispatcher [a\0b] cannot name its threads";
        assert_problem(&refused.unwrap_err(), "n", "a\0b", cause);
        terminate(&system);
    }

    #[test]
    fn an_alias_shares_the_pool_which_is_shut_down_with_the_system() {
        let system = system();
        let select = |id| {
            select_dispatcher(&system.0, Some(id))
                .ok()
                .unwrap()
                .dispatcher
        };
        let (own, alias) = (select("own"), select("alias"));
        assert!(Arc::ptr_eq(&own, &alias));
        assert!(!own.is_shut_down());
        terminate(&system);
        assert!(own.is_shut_down());
    }
}
