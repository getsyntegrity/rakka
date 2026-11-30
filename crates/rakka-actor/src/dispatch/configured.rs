// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Dispatchers.scala, actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala and actor/src/main/scala/org/apache/pekko/dispatch/ThreadPoolBuilder.scala (Apache-2.0).
//! What the configuration of a dispatcher asks for, as far as rakka can give it. What it cannot give is an error, never a
//! different dispatcher.
//!
//! Read: `type` (only `Dispatcher`), `executor` (`default-executor`, `fork-join-executor`, `thread-pool-executor`),
//! the pool sizes, `throughput`, `throughput-deadline-time` and `mailbox-requirement`. Not read: `shutdown-timeout`,
//! `attempt-teamwork`, `keep-alive-time`, `allow-core-timeout`, `task-peeking-mode`, `maximum-pool-size`,
//! `minimum-runnable` and `virtualize`: the pool of rakka is a fixed set of threads over one first-in, first-out queue.

use std::sync::Arc;
use std::time::Duration;

use crate::ConfigurationException;
use crate::actor::IllegalArgumentError;
use crate::config::{Config, SettingsError};
use crate::dispatch::bounded_node_queue::NonBlockingBoundedMailbox;
use crate::dispatch::deque_mailbox::UnboundedDequeBasedMailbox;
use crate::dispatch::mailboxes::{MailboxSelectionError, Mailboxes};
use crate::dispatch::message_queue::{MailboxType, UnboundedMailbox};
use crate::dispatch::queue_semantics::MessageQueueSemantics;
use crate::dispatch::single_consumer_mailbox::SingleConsumerOnlyUnboundedMailbox;

/// The part of a dispatcher configuration rakka honours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DispatcherConfig {
    pub(crate) parallelism: usize,
    pub(crate) throughput: usize,
    pub(crate) throughput_deadline_time: Duration,
    pub(crate) mailbox_requirement: Option<MessageQueueSemantics>,
}

/// `ThreadPoolConfig.scaledPoolSize`.
fn scaled_pool_size(processors: usize, floor: i32, factor: f64, ceiling: i32) -> i32 {
    // `as` saturates, as `Double.toInt` does
    let scaled = (processors as f64 * factor).ceil() as i32;
    scaled.max(floor).min(ceiling)
}

fn unsupported(id: &str, what: String) -> SettingsError {
    ConfigurationException::new(format!(
        "{what} of dispatcher [{id}] is not supported by rakka yet"
    ))
    .into()
}

/// The size of the pool that the `executor` named in `config` would have.
fn pool_size(id: &str, config: &Config, processors: usize) -> Result<usize, SettingsError> {
    let mut executor = config.get_string("executor")?;
    if executor == "default-executor" {
        // no `ExecutionContext` can be given to a system, so the fallback is the executor
        executor = config.get_string("default-executor.fallback")?;
    }
    let scaled = |section: &str, prefix: &str| -> Result<i32, SettingsError> {
        let key = |name: &str| format!("{section}.{prefix}-{name}");
        Ok(scaled_pool_size(
            processors,
            config.get_int(&key("min"))?,
            config.get_double(&key("factor"))?,
            config.get_int(&key("max"))?,
        ))
    };
    let size = match executor.as_str() {
        "fork-join-executor" => scaled("fork-join-executor", "parallelism")?,
        "thread-pool-executor" => {
            // with a bounded queue the pool grows and rejects, which a fixed set of threads cannot do
            if config.get_int("thread-pool-executor.task-queue-size")? > 0 {
                let what = "a positive thread-pool-executor.task-queue-size".to_owned();
                return Err(unsupported(id, what));
            }
            let fixed = "thread-pool-executor.fixed-pool-size";
            if config.get_string(fixed)? == "off" {
                scaled("thread-pool-executor", "core-pool-size")?
            } else {
                config.get_int(fixed)?
            }
        }
        other => return Err(unsupported(id, format!("executor [{other}]"))),
    };
    // a pool without threads would never run its actors; the JVM refuses to build one
    usize::try_from(size)
        .ok()
        .filter(|size| *size > 0)
        .ok_or_else(|| unsupported(id, format!("a pool of {size} threads")))
}

fn requirement(id: &str, name: &str) -> Result<Option<MessageQueueSemantics>, SettingsError> {
    let known = [
        MessageQueueSemantics::UNBOUNDED,
        MessageQueueSemantics::BOUNDED,
        MessageQueueSemantics::MULTIPLE_CONSUMER,
    ];
    if name.is_empty() || name == MessageQueueSemantics::MESSAGE_QUEUE.class_name() {
        return Ok(None);
    }
    let found = known.into_iter().find(|known| known.class_name() == name);
    found
        .map(Some)
        .ok_or_else(|| unsupported(id, format!("mailbox-requirement [{name}]")))
}

/// Reads `config`, the section of dispatcher `id` already over the one of the default dispatcher.
pub(crate) fn read_dispatcher(
    id: &str,
    config: &Config,
    processors: usize,
) -> Result<DispatcherConfig, SettingsError> {
    let kind = config.get_string("type")?;
    if kind != "Dispatcher" {
        return Err(unsupported(id, format!("type [{kind}]")));
    }
    let deadline = config.get_nanos_duration("throughput-deadline-time")?;
    Ok(DispatcherConfig {
        parallelism: pool_size(id, config, processors)?,
        // `Math.max(throughput, 1)` messages are taken in a turn
        throughput: usize::try_from(config.get_int("throughput")?).unwrap_or(0),
        throughput_deadline_time: u64::try_from(deadline.as_nanos())
            .map_or(Duration::ZERO, Duration::from_nanos),
        mailbox_requirement: requirement(id, &config.get_string("mailbox-requirement")?)?,
    })
}

/// `Mailboxes.lookupConfigurator` of an id that is not registered: the section `id` over the default mailbox.
pub(crate) fn configured_mailbox_type(
    config: &Config,
    id: &str,
) -> Result<Arc<dyn MailboxType>, MailboxSelectionError> {
    let refuse =
        |message: String| -> MailboxSelectionError { ConfigurationException::new(message).into() };
    // Pekko builds a `BoundedMailbox` for these two without looking for a section
    if id == "bounded" || id.starts_with("bounded-capacity:") {
        return Err(refuse(format!(
            "mailbox id [{id}] is not supported by rakka yet"
        )));
    }
    if !matches!(config.has_path(id), Ok(true)) {
        return Err(refuse(format!("Mailbox Type [{id}] not configured")));
    }
    let section = config
        .get_config(id)
        .and_then(|own| {
            let default = config.get_config(Mailboxes::DEFAULT_MAILBOX_ID)?;
            Ok(own.with_fallback(&default))
        })
        .map_err(|error| refuse(error.message().to_owned()))?;
    let class = section
        .get_string("mailbox-type")
        .map_err(|error| refuse(error.message().to_owned()))?;
    let cannot_instantiate = || {
        MailboxSelectionError::CannotInstantiate(IllegalArgumentError::new(format!(
            "Cannot instantiate MailboxType [{class}], defined in [{id}], make sure it has a public \
             constructor with [org.apache.pekko.actor.ActorSystem.Settings, com.typesafe.config.Config] \
             parameters"
        )))
    };
    Ok(match class.as_str() {
        "" => {
            return Err(refuse(format!(
                "The setting mailbox-type, defined in [{id}] is empty"
            )));
        }
        "org.apache.pekko.dispatch.UnboundedMailbox" => Arc::new(UnboundedMailbox),
        "org.apache.pekko.dispatch.SingleConsumerOnlyUnboundedMailbox" => {
            Arc::new(SingleConsumerOnlyUnboundedMailbox)
        }
        "org.apache.pekko.dispatch.UnboundedDequeBasedMailbox" => {
            Arc::new(UnboundedDequeBasedMailbox)
        }
        "org.apache.pekko.dispatch.NonBlockingBoundedMailbox" => {
            let capacity = section.get_int("mailbox-capacity").ok();
            let mailbox = capacity.and_then(|n| NonBlockingBoundedMailbox::new(n).ok());
            Arc::new(mailbox.ok_or_else(cannot_instantiate)?)
        }
        // a mailbox of Pekko that is not ported, or a class of the application, which only `Mailboxes::register` can give
        other if other.starts_with("org.apache.pekko.") => {
            return Err(refuse(format!(
                "mailbox-type [{other}] of mailbox [{id}] is not supported by rakka yet"
            )));
        }
        _ => return Err(cannot_instantiate()),
    })
}

/// The queue semantics of Pekko that a requirement of the table can name.
const PEKKO_SEMANTICS: [&str; 11] = [
    "org.apache.pekko.dispatch.MessageQueue",
    "org.apache.pekko.dispatch.MultipleConsumerSemantics",
    "org.apache.pekko.dispatch.UnboundedMessageQueueSemantics",
    "org.apache.pekko.dispatch.BoundedMessageQueueSemantics",
    "org.apache.pekko.dispatch.DequeBasedMessageQueueSemantics",
    "org.apache.pekko.dispatch.UnboundedDequeBasedMessageQueueSemantics",
    "org.apache.pekko.dispatch.BoundedDequeBasedMessageQueueSemantics",
    "org.apache.pekko.dispatch.ControlAwareMessageQueueSemantics",
    "org.apache.pekko.dispatch.UnboundedControlAwareMessageQueueSemantics",
    "org.apache.pekko.dispatch.BoundedControlAwareMessageQueueSemantics",
    "org.apache.pekko.event.LoggerMessageQueueSemantics",
];

/// `Mailboxes.mailboxBindings`: Pekko loads every class of `pekko.actor.mailbox.requirements` when the system starts.
/// rakka has no class loader: it can tell that a class does not exist only for a name under `org.apache.pekko.` and for
/// a key that holds an object (an unquoted name). A name of the application is accepted (Q-MBX-20, proposed).
pub(crate) fn check_requirement_table(config: &Config) -> Result<(), ConfigurationException> {
    let table = config
        .get_config("pekko.actor.mailbox.requirements")
        .map_err(|error| ConfigurationException::new(error.message()))?;
    for name in table.root_keys() {
        let mailbox = table.get_string(&format!("\"{name}\""));
        let missing = name.starts_with("org.apache.pekko.") && !PEKKO_SEMANTICS.contains(&&*name);
        if missing || mailbox.is_err() {
            let mailbox = mailbox.unwrap_or_default();
            return Err(ConfigurationException::new(format!(
                "Type [{name}] specified as pekko.actor.mailbox.requirement [{mailbox}] in config can't be loaded due \
                 to [{name}]"
            )));
        }
    }
    Ok(())
}

/// `Runtime.availableProcessors`.
pub(crate) fn available_processors() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::ActorRef;
    use crate::dispatch::message_queue::Envelope;
    use crate::dispatch::test_support::recorder;

    /// The section of the default dispatcher of the reference configuration, under `overrides`.
    fn read(overrides: &str, processors: usize) -> Result<DispatcherConfig, SettingsError> {
        let reference = Config::default_reference();
        let section = reference.get_config("pekko.actor.default-dispatcher")?;
        let config = Config::parse_string(overrides)?.with_fallback(&section);
        read_dispatcher("d", &config, processors)
    }

    fn rejection(overrides: &str) -> String {
        read(overrides, 4).unwrap_err().to_string()
    }

    #[test]
    fn the_default_dispatcher_of_the_reference_scales_with_the_processors_between_8_and_64() {
        let sizes = [1, 12, 200].map(|processors| read("", processors).unwrap().parallelism);
        assert_eq!(sizes, [8, 12, 64]);
        let read = read("", 4).unwrap();
        assert_eq!(read.throughput, 5);
        assert_eq!(read.throughput_deadline_time, Duration::ZERO);
        assert_eq!(read.mailbox_requirement, None);
    }

    #[test]
    fn a_thread_pool_that_is_not_fixed_has_the_scaled_core_size() {
        let config = "executor = thread-pool-executor";
        // core-pool-size: factor 3.0 between 8 and 64
        assert_eq!(read(config, 10).unwrap().parallelism, 30);
    }

    #[test]
    fn the_deadline_and_the_requirement_are_read() {
        let config = "throughput = -1\nthroughput-deadline-time = 2ms\n\
            mailbox-requirement = \"org.apache.pekko.dispatch.UnboundedMessageQueueSemantics\"";
        let read = read(config, 4).unwrap();
        assert_eq!(read.throughput, 0);
        assert_eq!(read.throughput_deadline_time, Duration::from_millis(2));
        assert_eq!(
            read.mailbox_requirement,
            Some(MessageQueueSemantics::UNBOUNDED)
        );
    }

    /// How many envelopes the queue of mailbox `id` takes, up to 100.
    fn capacity_of(config: &str, id: &str) -> (String, usize) {
        let config = Config::parse_string(config)
            .unwrap()
            .with_fallback(&Config::default_reference());
        let mailbox = Mailboxes::from_config(config).lookup(id).unwrap();
        let (_, dead_letters): (_, ActorRef) = recorder("pekko://sys/deadLetters");
        let queue = mailbox.create(&dead_letters);
        let envelope = || Envelope {
            message: Arc::new(0),
            sender: None,
        };
        let taken = (0..100)
            .take_while(|_| queue.enqueue(&dead_letters, envelope()))
            .count();
        (mailbox.produced_queue().class_name().to_owned(), taken)
    }

    #[test]
    fn mailbox_types_are_made_by_class_name_and_inherit_the_default_mailbox_settings() {
        let bounded = "own { mailbox-type = \"org.apache.pekko.dispatch.NonBlockingBoundedMailbox\" }\n\
            pekko.actor.default-mailbox.mailbox-capacity = 3";
        assert_eq!(capacity_of(bounded, "own").1, 3);
        let single = "own { mailbox-type = \"org.apache.pekko.dispatch.SingleConsumerOnlyUnboundedMailbox\" }";
        let promised = SingleConsumerOnlyUnboundedMailbox.produced_queue();
        assert_eq!(
            capacity_of(single, "own"),
            (promised.class_name().to_owned(), 100)
        );
    }

    #[test]
    fn a_mailbox_type_rakka_does_not_have_is_refused_where_it_is_selected() {
        let overrides = "ported { mailbox-type = \"org.apache.pekko.dispatch.UnboundedPriorityMailbox\" }\n\
            negative { mailbox-type = \"org.apache.pekko.dispatch.NonBlockingBoundedMailbox\", mailbox-capacity = -1 }";
        let config = Config::parse_string(overrides)
            .unwrap()
            .with_fallback(&Config::default_reference());
        let mailboxes = Mailboxes::from_config(config);
        let refused = |id: &str| mailboxes.lookup(id).err().unwrap().message().to_owned();
        assert_eq!(
            refused("ported"),
            "mailbox-type [org.apache.pekko.dispatch.UnboundedPriorityMailbox] of mailbox [ported] is not supported by rakka yet"
        );
        assert!(refused("negative").starts_with("Cannot instantiate MailboxType"));
        assert_eq!(
            refused("bounded"),
            "mailbox id [bounded] is not supported by rakka yet"
        );
        // the requirements of the reference: a deque is there, a `BoundedMailbox` is not
        let deque = "org.apache.pekko.dispatch.DequeBasedMessageQueueSemantics";
        let deque = MessageQueueSemantics::new(deque);
        assert!(mailboxes.lookup_by_queue_type(deque).is_ok());
        let bounded = MessageQueueSemantics::BOUNDED;
        assert!(mailboxes.lookup_by_queue_type(bounded).is_err());
        let unknown = MessageQueueSemantics::new("app.Unknown");
        assert!(mailboxes.lookup_by_queue_type(unknown).is_err());
    }

    #[test]
    fn what_rakka_cannot_give_is_an_error() {
        for (config, what) in [
            ("type = PinnedDispatcher", "type [PinnedDispatcher]"),
            (
                "executor = affinity-pool-executor",
                "executor [affinity-pool-executor]",
            ),
            (
                "executor = thread-pool-executor\nthread-pool-executor.task-queue-size = 1",
                "a positive thread-pool-executor.task-queue-size",
            ),
            (
                "executor = thread-pool-executor\nthread-pool-executor.fixed-pool-size = 0",
                "a pool of 0 threads",
            ),
            (
                "mailbox-requirement = app.Mine",
                "mailbox-requirement [app.Mine]",
            ),
        ] {
            let expected = format!(
                "ConfigurationException: {what} of dispatcher [d] is not supported by rakka yet"
            );
            assert_eq!(rejection(config), expected, "{config}");
        }
    }
}
