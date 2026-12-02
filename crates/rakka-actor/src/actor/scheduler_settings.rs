// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala and actor/src/main/resources/reference.conf (Apache-2.0).
//! `pekko.scheduler.*` as `LightArrayRevolverScheduler` reads and validates it (AC-SCH-008.1): `WheelSize`, `TickDuration`,
//! `ShutdownTimeout` and `maxFrequency`. A pure function of a `Config` and of the platform, so it is tested without a system.

use crate::actor::errors::IllegalArgumentError;
use crate::config::{Config, ConfigError};
use crate::util::helpers::Requiring;

/// Why the settings of the scheduler cannot be used.
#[derive(Clone, Debug)]
pub(crate) enum SchedulerSettingsError {
    /// A key is missing, has the wrong type or is not a duration.
    Config(ConfigError),
    /// `IllegalArgumentException`: `ticks-per-wheel` or `tick-duration` do not meet the requirements.
    IllegalArgument(IllegalArgumentError),
}

impl From<ConfigError> for SchedulerSettingsError {
    fn from(error: ConfigError) -> Self {
        SchedulerSettingsError::Config(error)
    }
}

impl From<IllegalArgumentError> for SchedulerSettingsError {
    fn from(error: IllegalArgumentError) -> Self {
        SchedulerSettingsError::IllegalArgument(error)
    }
}

/// The validated `pekko.scheduler` settings of the wheel.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SchedulerSettings {
    /// `TickDuration`, in nanoseconds: read in whole milliseconds, at least 1 ms (10 ms on Windows).
    pub(crate) tick_nanos: i64,
    /// `WheelSize` (`ticks-per-wheel`).
    pub(crate) ticks_per_wheel: u32,
    /// `ShutdownTimeout`, in nanoseconds, read in whole milliseconds. Never negative (Q-SCH-7).
    pub(crate) shutdown_timeout_nanos: i64,
    /// The warning the scheduler logs when it adjusts `tick-duration` (`error-on-tick-duration-verification-failed = off`).
    pub(crate) tick_adjustment_warning: Option<String>,
}

impl SchedulerSettings {
    /// `WheelSize`, `TickDuration` and `ShutdownTimeout` of `config` on the given platform.
    pub(crate) fn from_config(
        config: &Config,
        is_windows: bool,
    ) -> Result<SchedulerSettings, SchedulerSettingsError> {
        let ticks = config
            .get_int("pekko.scheduler.ticks-per-wheel")?
            .requiring_with(
                |ticks| ticks & ticks.wrapping_sub(1) == 0,
                "ticks-per-wheel must be a power of 2",
            )?;
        // Q-SCH-6 (Owner): Pekko lets 0 and Int.MinValue through and ends with a wheel that runs no delayed task
        let ticks_per_wheel = ticks
            .requiring(
                ticks > 0,
                format!("ticks-per-wheel must be greater than 0, but is [{ticks}]"),
            )?
            .unsigned_abs();
        let (tick_nanos, tick_adjustment_warning) = tick_duration(config, is_windows)?;
        let timeout_nanos = config
            .get_millis_duration("pekko.scheduler.shutdown-timeout")?
            .as_nanos();
        // Q-SCH-7 (Owner): Pekko keeps a negative timeout and `close()` then fails with a `TimeoutException`
        let shutdown_timeout = timeout_nanos.requiring(
            timeout_nanos >= 0,
            format!(
                "shutdown-timeout must not be negative, but is [{}] ms",
                timeout_nanos / 1_000_000
            ),
        )?;
        Ok(SchedulerSettings {
            tick_nanos,
            ticks_per_wheel,
            shutdown_timeout_nanos: shutdown_timeout,
            tick_adjustment_warning,
        })
    }
}

/// `TickDuration`: the nanoseconds, and the warning when it was adjusted to the minimum of the platform.
fn tick_duration(
    config: &Config,
    is_windows: bool,
) -> Result<(i64, Option<String>), SchedulerSettingsError> {
    const MILLI: i64 = 1_000_000;
    let from_config = config
        .get_millis_duration("pekko.scheduler.tick-duration")?
        .as_nanos();
    let error_on_verification_failed =
        config.get_boolean("pekko.scheduler.error-on-tick-duration-verification-failed")?;
    let (minimum_millis, message) = if from_config >= 10 * MILLI {
        return Ok((from_config, None));
    } else if is_windows {
        (
            10,
            "minimum supported pekko.scheduler.tick-duration on Windows is 10ms",
        )
    } else if from_config < MILLI {
        (1, "minimum supported pekko.scheduler.tick-duration is 1ms")
    } else {
        return Ok((from_config, None));
    };
    if error_on_verification_failed {
        return Err(IllegalArgumentError::new(format!("requirement failed: {message}")).into());
    }
    let warning = format!("requirement failed: {message}, adjusted to {minimum_millis}ms now.");
    Ok((minimum_millis * MILLI, Some(warning)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_MS: i64 = 1_000_000;
    const TEN_MS: i64 = 10 * ONE_MS;

    fn settings_with(overrides: &str, is_windows: bool) -> Result<SchedulerSettings, String> {
        let config = Config::parse_string(overrides)
            .unwrap()
            .with_fallback(&Config::default_reference());
        SchedulerSettings::from_config(&config, is_windows).map_err(|error| match error {
            SchedulerSettingsError::IllegalArgument(e) => e.message().to_string(),
            SchedulerSettingsError::Config(e) => format!("config: {}", e.message()),
        })
    }

    #[test]
    fn the_reference_settings_are_ten_ms_tick_512_buckets_and_five_s_shutdown() {
        let settings = settings_with("", false).unwrap();
        assert_eq!(settings.tick_nanos, TEN_MS);
        assert_eq!(settings.ticks_per_wheel, 512);
        assert_eq!(settings.shutdown_timeout_nanos, 5_000_000_000);
        assert_eq!(settings.tick_adjustment_warning, None);
    }

    #[test]
    fn ticks_per_wheel_must_be_a_power_of_two() {
        let error = settings_with("pekko.scheduler.ticks-per-wheel = 3", false).unwrap_err();
        assert_eq!(
            error,
            "requirement failed: ticks-per-wheel must be a power of 2"
        );
        let settings = settings_with("pekko.scheduler.ticks-per-wheel = 1024", false).unwrap();
        assert_eq!(settings.ticks_per_wheel, 1024);
    }

    /// Q-SCH-6 (accepted by the Owner): Pekko lets 0 and Int.MinValue through the power-of-two check and ends with a scheduler
    /// that never runs a delayed task; Rakka rejects them before the wheel is built. The other negatives keep Pekko's message.
    #[test]
    fn a_wheel_without_buckets_is_rejected_before_it_is_built() {
        for rejected in ["0", "-2147483648"] {
            let text = format!("pekko.scheduler.ticks-per-wheel = {rejected}");
            let error = settings_with(&text, false).unwrap_err();
            let expected = format!(
                "requirement failed: ticks-per-wheel must be greater than 0, but is [{rejected}]"
            );
            assert_eq!(error, expected);
        }
        let error = settings_with("pekko.scheduler.ticks-per-wheel = -3", false).unwrap_err();
        assert_eq!(
            error,
            "requirement failed: ticks-per-wheel must be a power of 2"
        );
    }

    #[test]
    fn a_tick_duration_below_one_ms_is_an_error_when_the_verification_is_on() {
        let error = settings_with("pekko.scheduler.tick-duration = 1ns", false).unwrap_err();
        assert_eq!(
            error,
            "requirement failed: minimum supported pekko.scheduler.tick-duration is 1ms"
        );
    }

    #[test]
    fn a_tick_duration_below_one_ms_is_adjusted_with_a_warning_when_the_verification_is_off() {
        let text = "pekko.scheduler.tick-duration = 1ns\n\
                    pekko.scheduler.error-on-tick-duration-verification-failed = off";
        let settings = settings_with(text, false).unwrap();
        assert_eq!(settings.tick_nanos, ONE_MS);
        assert_eq!(
            settings.tick_adjustment_warning.as_deref(),
            Some(
                "requirement failed: minimum supported pekko.scheduler.tick-duration is 1ms, adjusted to 1ms now."
            )
        );
    }

    #[test]
    fn on_windows_the_minimum_tick_duration_is_ten_ms() {
        let error = settings_with("pekko.scheduler.tick-duration = 5ms", true).unwrap_err();
        assert_eq!(
            error,
            "requirement failed: minimum supported pekko.scheduler.tick-duration on Windows is 10ms"
        );
        let text = "pekko.scheduler.tick-duration = 1ns\n\
                    pekko.scheduler.error-on-tick-duration-verification-failed = off";
        let settings = settings_with(text, true).unwrap();
        assert_eq!(settings.tick_nanos, TEN_MS);
        assert_eq!(
            settings.tick_adjustment_warning.as_deref(),
            Some(
                "requirement failed: minimum supported pekko.scheduler.tick-duration on Windows is 10ms, adjusted to 10ms now."
            )
        );
    }

    #[test]
    fn a_tick_duration_that_meets_the_minimum_is_kept_and_read_in_whole_milliseconds() {
        let settings = settings_with("pekko.scheduler.tick-duration = 1500us", false).unwrap();
        assert_eq!(settings.tick_nanos, ONE_MS);
        assert_eq!(settings.tick_adjustment_warning, None);
        let settings = settings_with("pekko.scheduler.tick-duration = 20ms", true).unwrap();
        assert_eq!(settings.tick_nanos, 2 * TEN_MS);
    }

    #[test]
    fn the_shutdown_timeout_is_read_in_whole_milliseconds() {
        let settings = settings_with("pekko.scheduler.shutdown-timeout = 2500us", false).unwrap();
        assert_eq!(settings.shutdown_timeout_nanos, 2_000_000);
    }

    /// Q-SCH-7 (accepted by the Owner): Pekko keeps a negative timeout and `close()` then fails with a `TimeoutException`;
    /// Rakka rejects it when the settings are read. It is not clamped to zero.
    #[test]
    fn a_negative_shutdown_timeout_is_rejected_not_clamped() {
        let error = settings_with("pekko.scheduler.shutdown-timeout = -1s", false).unwrap_err();
        assert_eq!(
            error,
            "requirement failed: shutdown-timeout must not be negative, but is [-1000] ms"
        );
        let settings = settings_with("pekko.scheduler.shutdown-timeout = 0s", false).unwrap();
        assert_eq!(settings.shutdown_timeout_nanos, 0);
    }

    #[test]
    fn a_value_of_the_wrong_type_is_a_config_error_not_an_illegal_argument() {
        for key in [
            "ticks-per-wheel",
            "tick-duration",
            "shutdown-timeout",
            "error-on-tick-duration-verification-failed",
        ] {
            let text = format!("pekko.scheduler.{key} = [1]");
            let error = settings_with(&text, false).unwrap_err();
            assert!(error.starts_with("config: "), "{key}: {error}");
        }
    }

    /// True when an `allow(..)` or `expect(..)` attribute in `source` names `dead_code`, however it is spelled or spaced.
    fn hides_dead_code(source: &str) -> bool {
        let squeezed: String = source.split_whitespace().collect();
        ["allow(", "expect("]
            .iter()
            .flat_map(|attribute| squeezed.split(attribute).skip(1))
            .any(|rest| {
                rest.split(')')
                    .next()
                    .is_some_and(|args| args.contains("dead_code"))
            })
    }

    /// Nothing may hide unused code again: not in the module, among the declarations of `actor` or crate-wide.
    #[test]
    fn the_settings_do_not_hide_unused_code_from_the_compiler() {
        assert!(hides_dead_code(
            "#[cfg_attr(not(test), allow( unused ,\n dead_code ))]"
        ));
        assert!(!hides_dead_code("#[allow(unused_variables)] // dead_code"));
        let module = include_str!("scheduler_settings.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        for source in [module, include_str!("mod.rs"), include_str!("../lib.rs")] {
            assert!(!hides_dead_code(source));
        }
    }
}
