// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Dispatchers.scala (Apache-2.0).
//! `Dispatchers`: the dispatchers a deployment can name, made from the configuration the first time each is asked for.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::actor::cell::DEFAULT_DISPATCHER_ID;
use crate::config::{Config, ConfigError, SettingsError, ValueType};
use crate::dispatch::configured::{available_processors, read_dispatcher};
use crate::dispatch::dispatcher::{Dispatcher, Executor, ThreadPool, spawn_worker};
use crate::dispatch::queue_semantics::MessageQueueSemantics;
use crate::dispatch::turn::TurnPolicy;
use crate::util::clock::Clock;

/// `MaxDispatcherAliasDepth`.
const MAX_ALIAS_DEPTH: usize = 20;

/// A dispatcher other than the default one.
pub(crate) struct Configured {
    /// The id of its section, which differs from the one asked for through an alias.
    pub(crate) id: Arc<str>,
    pub(crate) dispatcher: Arc<Dispatcher>,
    pub(crate) mailbox_requirement: Option<MessageQueueSemantics>,
    /// Its section names a `mailbox-type`.
    pub(crate) has_mailbox_type: bool,
}

/// `dispatcherConfig.hasPath("mailbox-type") && getString("mailbox-type") != ""` of a section.
pub(crate) fn names_mailbox_type(section: &Config) -> bool {
    let named = section.get_string("mailbox-type");
    named.is_ok_and(|mailbox_type| !mailbox_type.is_empty())
}

/// What an id of a dispatcher leads to.
pub(crate) enum Found {
    /// `pekko.actor.default-dispatcher`, also through an alias.
    Default,
    Configured {
        configured: Arc<Configured>,
        /// This lookup made it: its pool has to be shut down with the system.
        made_now: bool,
    },
}

#[derive(Debug)]
pub(crate) enum DispatcherError {
    /// The id is nowhere in the configuration.
    NotConfigured,
    /// What looking it up threw, as `Throwable.toString` prints it.
    Problem(String),
}

fn problem(message: impl std::fmt::Display) -> DispatcherError {
    DispatcherError::Problem(format!(
        "org.apache.pekko.ConfigurationException: {message}"
    ))
}

/// An error of the configuration library keeps its own class.
fn config_problem(error: ConfigError) -> DispatcherError {
    DispatcherError::Problem(format!(
        "com.typesafe.config.ConfigException${}: {}",
        error.kind().java_name(),
        error.message()
    ))
}

/// The dispatchers made so far, by every id they were asked for (an alias shares the one of its target).
#[derive(Default)]
pub(crate) struct Dispatchers {
    made: Mutex<HashMap<String, Arc<Configured>>>,
}

impl Dispatchers {
    pub(crate) fn lookup(
        &self,
        config: &Config,
        system_name: &str,
        clock: Arc<dyn Clock>,
        id: &str,
    ) -> Result<Found, DispatcherError> {
        if id == DEFAULT_DISPATCHER_ID {
            return Ok(Found::Default);
        }
        // held while a pool is made, so that one section has one pool
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        let found = |configured: &Arc<Configured>, made_now| Found::Configured {
            configured: configured.clone(),
            made_now,
        };
        if let Some(configured) = made.get(id) {
            return Ok(found(configured, false));
        }
        let actual = resolve_alias(config, id)?;
        if actual == DEFAULT_DISPATCHER_ID {
            return Ok(Found::Default);
        }
        let (configured, made_now) = match made.get(&actual) {
            Some(configured) => (configured.clone(), false),
            None => (Arc::new(make(config, system_name, clock, &actual)?), true),
        };
        made.insert(actual, configured.clone());
        made.insert(id.to_owned(), configured.clone());
        Ok(found(&configured, made_now))
    }
}

/// A dispatcher id whose value is a string is an alias of the id the string names.
fn resolve_alias(config: &Config, id: &str) -> Result<String, DispatcherError> {
    let mut actual = id.to_owned();
    for depth in 0..=MAX_ALIAS_DEPTH {
        if !matches!(config.has_path(&actual), Ok(true)) {
            return Err(match depth {
                0 => DispatcherError::NotConfigured,
                _ => problem(format_args!("Dispatcher [{actual}] not configured")),
            });
        }
        match config
            .get_value(&actual)
            .map_err(config_problem)?
            .value_type()
        {
            ValueType::Object => return Ok(actual),
            ValueType::String => actual = config.get_string(&actual).map_err(config_problem)?,
            other => {
                return Err(problem(format_args!(
                    "Expected either a dispatcher config or an alias at [{actual}] but found [{}]",
                    other.name()
                )));
            }
        }
    }
    Err(problem(format_args!(
        "Didn't find a concrete dispatcher config after following {MAX_ALIAS_DEPTH}, \
         is there a loop in your config? last looked for id was {actual}"
    )))
}

fn make(
    config: &Config,
    system_name: &str,
    clock: Arc<dyn Clock>,
    id: &str,
) -> Result<Configured, DispatcherError> {
    let default = config
        .get_config(DEFAULT_DISPATCHER_ID)
        .map_err(config_problem)?;
    let section = config
        .get_config(id)
        .map_err(config_problem)?
        .with_fallback(&default);
    let read =
        read_dispatcher(id, &section, available_processors()).map_err(|error| match error {
            SettingsError::Config(error) => config_problem(error),
            SettingsError::Configuration(error) => problem(error.message()),
        })?;
    // the threads are named after the id, and a thread name with a NUL cannot be given to the operating system
    if id.contains('\0') {
        return Err(problem(format_args!(
            "the id of dispatcher [{id}] cannot name its threads"
        )));
    }
    let (system_name, threads_of) = (system_name.to_owned(), id.to_owned());
    let (parallelism, numbers) = (read.parallelism, AtomicUsize::new(0));
    // one counter for every generation, as they share one `MonitorableThreadFactory` (`ThreadPoolBuilder.scala:240-251`)
    let pool = move || -> std::io::Result<Arc<dyn Executor>> {
        let pool = ThreadPool::start_spawning(&system_name, parallelism, |thread, work| {
            let number = numbers.fetch_add(1, Ordering::Relaxed) + 1;
            let name = format!("{system_name}-{threads_of}-{number}");
            spawn_worker(thread.name(name), work)
        })?;
        Ok(Arc::new(pool))
    };
    let turns = TurnPolicy::new(read.throughput, read.throughput_deadline_time);
    let dispatcher = Dispatcher::with_factory(pool, turns, clock);
    // Q-DSP-11 (a): the first generation is created with the dispatcher
    dispatcher.first_generation().map_err(|e| {
        problem(format_args!(
            "cannot create the threads of dispatcher [{id}]: {e}"
        ))
    })?;
    Ok(Configured {
        id: id.into(),
        dispatcher,
        mailbox_requirement: read.mailbox_requirement,
        has_mailbox_type: names_mailbox_type(&section),
    })
}
