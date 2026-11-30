// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Dispatchers.scala, actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala and actor/src/main/scala/org/apache/pekko/dispatch/ThreadPoolBuilder.scala (Apache-2.0).
//! What the configuration of a dispatcher asks for, as far as rakka can give it. What it cannot give is an error, never a
//! different dispatcher.
//!
//! Read: `type` (only `Dispatcher`), `executor` (`default-executor`, `fork-join-executor`, `thread-pool-executor`),
//! the pool sizes, `throughput`, `throughput-deadline-time` and `mailbox-requirement`. Not read: `shutdown-timeout`,
//! `attempt-teamwork`, `keep-alive-time`, `allow-core-timeout`, `task-peeking-mode`, `maximum-pool-size`,
//! `minimum-runnable` and `virtualize`: the pool of rakka is a fixed set of threads over one first-in, first-out queue.

use std::time::Duration;

use crate::ConfigurationException;
use crate::config::{Config, SettingsError};
use crate::dispatch::queue_semantics::MessageQueueSemantics;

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

/// `Runtime.availableProcessors`.
pub(crate) fn available_processors() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

#[cfg(test)]
mod tests {
    use super::*;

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
