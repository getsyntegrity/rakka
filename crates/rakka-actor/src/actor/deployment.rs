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
