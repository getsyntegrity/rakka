// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
//! `ActorSystem(name, config)`: an actor system built from a `Config` (AC-CFG-003, AC-CFG-020). The shape of this API is
//! the accepted decision Q-SYS-7 (a).

use std::error::Error;
use std::fmt;
use std::time::Duration;

use crate::actor::cell::DEFAULT_DISPATCHER_ID;
use crate::actor::errors::IllegalArgumentError;
use crate::actor::scheduler_settings::{SchedulerSettings, SchedulerSettingsError};
use crate::actor::system::{self, ActorSystem, check_name};
use crate::actor::{ActorError, DeployerError, ErrorClass};
use crate::config::{
    ClassNotFoundError, Config, LOCAL_ACTOR_REF_PROVIDER, ProviderSelection, Settings,
    SettingsError, amend_slf4j_config,
};
use crate::dispatch::configured::{available_processors, check_requirement_table, read_dispatcher};
use crate::dispatch::mailboxes::{MailboxSelectionError, Mailboxes};
use crate::util::helpers::IS_WINDOWS;

/// Why [`ActorSystem::create_from_config`] did not create the system.
#[derive(Clone, Debug)]
pub enum CreateError {
    /// The name of the system, or what starting the system throws.
    Actor(ActorError),
    /// `new ActorSystem.Settings(..)`.
    Settings(SettingsError),
    /// A deployment of `pekko.actor.deployment`.
    Deployer(DeployerError),
    /// `pekko.actor.provider` names a provider other than the local one.
    ClassNotFound(ClassNotFoundError),
}

impl CreateError {
    /// Simple name of the Java exception class.
    pub fn simple_class_name(&self) -> &'static str {
        match self {
            Self::Actor(e) => e.class().java_name().rsplit('.').next().unwrap_or_default(),
            Self::Settings(e) => e.java_name(),
            Self::Deployer(e) => e.simple_class_name(),
            Self::ClassNotFound(_) => "ClassNotFoundException",
        }
    }

    /// `getMessage`.
    pub fn message(&self) -> &str {
        match self {
            Self::Actor(e) => e.message(),
            Self::Settings(e) => e.message(),
            Self::Deployer(e) => e.message(),
            Self::ClassNotFound(e) => e.message(),
        }
    }
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.simple_class_name(), self.message())
    }
}

impl Error for CreateError {}

/// The only provider is the local one. Pekko without the module of another provider on its class path throws this too;
/// with it, it would start a remote or cluster system, which rakka does not have: a temporary refusal (Q-CFG-31,
/// proposed), never a local system in its place.
fn check_provider(selection: &ProviderSelection) -> Result<(), CreateError> {
    match selection.fqcn() {
        LOCAL_ACTOR_REF_PROVIDER => Ok(()),
        other => Err(CreateError::ClassNotFound(ClassNotFoundError::new(other))),
    }
}

/// `runtime` with what `pekko.actor.default-dispatcher` asks for.
fn with_default_dispatcher(
    runtime: system::Settings,
    settings: &Settings,
) -> Result<system::Settings, SettingsError> {
    let section = settings.config().get_config(DEFAULT_DISPATCHER_ID)?;
    let dispatcher = read_dispatcher(DEFAULT_DISPATCHER_ID, &section, available_processors())?;
    Ok(system::Settings {
        parallelism: dispatcher.parallelism,
        throughput: dispatcher.throughput,
        throughput_deadline_time: dispatcher.throughput_deadline_time,
        mailbox_requirement: dispatcher.mailbox_requirement,
        ..runtime
    })
}

/// `runtime` with the mailboxes of the configuration. The default one is made now: the guardians take it, and a system
/// whose default mailbox cannot be made does not start.
fn with_configured_mailboxes(
    runtime: system::Settings,
    settings: &Settings,
) -> Result<system::Settings, CreateError> {
    check_requirement_table(settings.config())
        .map_err(|error| CreateError::Settings(error.into()))?;
    let mailboxes = Mailboxes::from_config(settings.config().clone());
    if let Err(error) = mailboxes.select(Mailboxes::DEFAULT_MAILBOX_ID) {
        let class = match error {
            MailboxSelectionError::Configuration(_) => ErrorClass::Configuration,
            _ => ErrorClass::IllegalArgument,
        };
        return Err(CreateError::Actor(ActorError::new(class, error.message())));
    }
    Ok(system::Settings {
        mailboxes,
        ..runtime
    })
}

/// The wheel of the scheduler: `pekko.scheduler.tick-duration` and `ticks-per-wheel`, validated as
/// `LightArrayRevolverScheduler` does (AC-SCH-008.1). `shutdown-timeout` is validated and not used yet (AC-SCH-014).
/// A wheel without buckets (`ticks-per-wheel` of 0 or less, which Pekko lets through) is refused here (Q-SCH-6, proposed).
fn with_scheduler_wheel(
    runtime: system::Settings,
    settings: &Settings,
) -> Result<system::Settings, CreateError> {
    let wheel =
        SchedulerSettings::from_config(settings.config(), IS_WINDOWS).map_err(|e| match e {
            SchedulerSettingsError::Config(error) => CreateError::Settings(error.into()),
            SchedulerSettingsError::IllegalArgument(error) => CreateError::Actor(error.into()),
        })?;
    let ticks_per_wheel = usize::try_from(wheel.ticks_per_wheel)
        .ok()
        .filter(|ticks| *ticks > 0)
        .ok_or_else(|| {
            let message = "ticks-per-wheel must be greater than 0";
            CreateError::Actor(IllegalArgumentError::new(message).into())
        })?;
    Ok(system::Settings {
        scheduler_tick_duration: Duration::from_nanos(wheel.tick_nanos.unsigned_abs()),
        scheduler_ticks_per_wheel: ticks_per_wheel,
        ..runtime
    })
}

impl ActorSystem {
    /// `ActorSystem(name)`: [`create_from_config`](Self::create_from_config) over what [`Config::load`] reads, that is
    /// `application.conf` of the working directory (none is an empty one) over the embedded reference configuration. A
    /// file that cannot be read or parsed, or that the settings reject, is an error, reported before the name is checked.
    ///
    /// Not covered, where `ConfigFactory.load` does more: `application.json` and `application.properties`; system
    /// properties (`-D`, `config.file`, `config.resource`, `config.url`) and `CONFIG_FORCE_` environment overrides
    /// (Q-CFG-16); the class path (the file is looked up in the working directory only, and the only reference is the one
    /// of `pekko-actor`: no `reference.conf` of the application or of other modules, no `reference-overrides`); and
    /// `include` statements, which find nothing (a plain one is ignored, a `required` one is an error, Q-CFG-14).
    pub fn create(name: &str) -> Result<ActorSystem, CreateError> {
        let config = Config::load(None).map_err(|e| CreateError::Settings(e.into()))?;
        Self::create_from_config(name, config)
    }

    /// `ActorSystem(name, config)`: `config` over the reference configuration, amended by `amendSlf4jConfig`, read by
    /// `ActorSystem.Settings` and then by the runtime settings and the deployer. The first error stops the creation.
    ///
    /// The default dispatcher takes its pool size, `throughput`, `throughput-deadline-time` and `mailbox-requirement`
    /// from `pekko.actor.default-dispatcher`; a `type`, `executor`, bounded task queue or requirement that rakka cannot
    /// give is a `ConfigurationException`. `shutdown-timeout`, `attempt-teamwork` and the other tuning keys of the
    /// executors are not read, nor is `pekko.actor.internal-dispatcher` (the guardians run on four threads of their own,
    /// with the turn limits of the default dispatcher).
    ///
    /// Mailboxes are read from the configuration: the id of `Props::with_mailbox_id` or of a deployment, the default
    /// mailbox and `pekko.actor.mailbox.requirements`. The mailbox types are `UnboundedMailbox`,
    /// `SingleConsumerOnlyUnboundedMailbox`, `UnboundedDequeBasedMailbox` and `NonBlockingBoundedMailbox` (its
    /// `mailbox-capacity`); another one fails where it is selected.
    ///
    /// rakka has no `Slf4jLogger`, so it is not on the classpath of `amendSlf4jConfig`.
    ///
    /// A `pekko.actor.provider` other than `local` (or its class name) is [`CreateError::ClassNotFound`]: rakka has no
    /// remote or cluster provider, and no way to register one.
    ///
    /// Limits: nothing resolves these names yet, so configurations Pekko rejects at start-up are accepted: class names
    /// that do not exist in `pekko.logging-filter`, `pekko.scheduler.implementation`, `pekko.loggers` and `pekko.library-extensions`.
    /// A `guardian-supervisor-strategy` name is looked up among Pekko's two strategies only, and an unknown one is a
    /// `ConfigurationException` where Pekko throws `ClassNotFoundException` (Q-CFG-31, proposed).
    pub fn create_from_config(name: &str, config: Config) -> Result<ActorSystem, CreateError> {
        // The name is checked before the configuration is read.
        check_name(name).map_err(CreateError::Actor)?;
        let config = config.with_fallback(&Config::default_reference());
        let config =
            amend_slf4j_config(&config, |_| false).map_err(|e| CreateError::Settings(e.into()))?;
        let settings = Settings::new(name, config).map_err(CreateError::Settings)?;
        check_provider(&settings.provider_selection)?;
        let runtime = system::Settings::from_config(&settings).map_err(CreateError::Deployer)?;
        let runtime = with_default_dispatcher(runtime, &settings).map_err(CreateError::Settings)?;
        let runtime = with_configured_mailboxes(runtime, &settings)?;
        let runtime = with_scheduler_wheel(runtime, &settings)?;
        let system = Self::create_with_settings(name, runtime).map_err(CreateError::Actor)?;
        // No other handle of the system exists yet, so this is the only write.
        system.0.config_settings.get_or_init(|| Box::new(settings));
        Ok(system)
    }

    /// `system.settings` of a system created with [`ActorSystem::create`] or [`ActorSystem::create_from_config`]; `None`
    /// for one created without a configuration.
    pub fn config_settings(&self) -> Option<&Settings> {
        self.0.config_settings.get().map(|settings| &**settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::dispatcher::spawn_faults;

    /// What `create` answers when only `allowed` worker threads can be created.
    fn refusal_with_threads(allowed: usize, create: impl FnOnce() -> Option<String>) -> String {
        spawn_faults::allow(Some(allowed));
        let refusal = create();
        spawn_faults::allow(None);
        refusal.expect("refused")
    }

    #[test]
    fn a_dispatcher_whose_threads_cannot_be_created_is_an_error_of_the_creation() {
        let from_config = |allowed| {
            refusal_with_threads(allowed, || {
                let two = "pekko.actor.default-dispatcher.fork-join-executor { parallelism-min = 2, parallelism-max = 2 }";
                let config = Config::parse_string(two).unwrap();
                let created = ActorSystem::create_from_config("sys", config);
                created.err().map(|error| error.to_string())
            })
        };
        let cannot = |dispatcher: &str| {
            format!(
                "ConfigurationException: cannot create the threads of dispatcher [{dispatcher}]: no more threads"
            )
        };
        assert_eq!(from_config(1), cannot("pekko.actor.default-dispatcher"));
        // the default dispatcher has its two threads, the internal one cannot have its four
        assert_eq!(from_config(3), cannot("pekko.actor.internal-dispatcher"));
        let by_settings = refusal_with_threads(0, || {
            let created = ActorSystem::create_with_settings("sys", system::Settings::default());
            created.err().map(|error| error.message().to_owned())
        });
        assert_eq!(
            by_settings,
            "cannot create the threads of dispatcher [pekko.actor.default-dispatcher]: no more threads"
        );
    }
}
