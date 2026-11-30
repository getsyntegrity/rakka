// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala (Apache-2.0).
//! The dispatcher a deployment asks for (`LocalActorRefProvider.actorOf`).

use std::sync::Arc;

use crate::actor::ActorPath;
use crate::actor::cell::DEFAULT_DISPATCHER_ID;
use crate::actor::deploy::{Deploy, RouterConfig};
use crate::actor::system::{ActorSystem, SystemInner};
use crate::config::Config;
use crate::dispatch::dispatcher::Dispatcher;
use crate::dispatch::dispatchers::{DispatcherError, Found, names_mailbox_type};
use crate::dispatch::queue_semantics::MessageQueueSemantics;
use crate::event::WarningEvent;

/// `Deploy.DispatcherSameAsParent`.
const SAME_AS_PARENT: &str = "..";

/// The dispatcher of an actor about to be made, and what it says about the actor's mailbox.
pub(crate) struct Selected {
    pub(crate) dispatcher: Arc<Dispatcher>,
    pub(crate) mailbox_requirement: Option<MessageQueueSemantics>,
    /// The id of the section of the dispatcher.
    pub(crate) section: Arc<str>,
    /// The section is also the mailbox of an actor that selects none.
    pub(crate) has_mailbox_type: bool,
}

/// `props.dispatcher` once the deployment is applied: what the deployment says wins over what the props carry, and `..`
/// is the dispatcher of the parent, which is only asked for then. `None` is the default dispatcher, not named.
pub(crate) fn dispatcher_id(
    deploy: Option<&Deploy>,
    carried: Option<Arc<str>>,
    parent: impl FnOnce() -> Option<Arc<str>>,
) -> Option<Arc<str>> {
    let given = deploy.map(Deploy::dispatcher).filter(|id| !id.is_empty());
    match given.map(Arc::from).or(carried) {
        Some(id) if &*id == SAME_AS_PARENT => {
            Some(parent().unwrap_or_else(|| DEFAULT_DISPATCHER_ID.into()))
        }
        other => other,
    }
}

/// `pekko.actor.debug.router-misconfiguration`: warns that the deployment of an actor names a router. Props cannot
/// declare one in rakka, and an actor whose props declare none is a plain actor in Pekko too, whatever its deployment
/// says (`ActorRefProvider.scala:672-680`).
pub(crate) fn warn_about_ignored_router(
    system: &SystemInner,
    path: &ActorPath,
    deploy: Option<&Deploy>,
) {
    let asked = system
        .config_settings
        .get()
        .is_some_and(|settings| settings.debug_router_misconfiguration);
    if !asked || deploy.is_none_or(|deploy| *deploy.router_config() == RouterConfig::NoRouter) {
        return;
    }
    system.events.publish_warning(WarningEvent {
        log_source: "LocalActorRefProvider".to_owned(),
        log_class: "org.apache.pekko.actor.LocalActorRefProvider".to_owned(),
        message: Some(format!(
            "Configuration says that [{path}] should be a router, but code disagrees. Remove the config or add a \
             routerConfig to its Props."
        )),
    });
}

/// The dispatcher `id` names in `system`. One made now is shut down when the system terminates.
pub(crate) fn select_dispatcher(
    system: &Arc<SystemInner>,
    id: Option<&str>,
) -> Result<Selected, DispatcherError> {
    let default = |has_mailbox_type| Selected {
        dispatcher: system.dispatcher.clone(),
        mailbox_requirement: system.settings.mailbox_requirement,
        section: DEFAULT_DISPATCHER_ID.into(),
        has_mailbox_type,
    };
    let Some(id) = id else {
        return Ok(default(false));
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
        // a deployment that names the default dispatcher takes the `mailbox-type` of its section too
        let section = config.get_config(DEFAULT_DISPATCHER_ID);
        return Ok(default(
            section.is_ok_and(|section| names_mailbox_type(&section)),
        ));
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
        section: configured.id.clone(),
        has_mailbox_type: configured.has_mailbox_type,
    })
}
