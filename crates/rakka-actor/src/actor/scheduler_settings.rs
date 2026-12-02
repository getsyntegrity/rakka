// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala and actor/src/main/resources/reference.conf (Apache-2.0).
//! `pekko.scheduler.*` as `LightArrayRevolverScheduler` reads and validates it (AC-SCH-008.1): `WheelSize`, `TickDuration`,
//! `ShutdownTimeout` and `maxFrequency`. A pure function of a `Config` and of the platform, so it is tested without a system.

// Not read by the system yet: remove this attribute in the wiring PR (PR-2), which reads it in `ActorSystem::create_from_config`.
#![cfg_attr(not(test), allow(dead_code))]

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
    pub(crate) ticks_per_wheel: i32,
    /// `ShutdownTimeout`, in nanoseconds, read in whole milliseconds. It may be negative, as Pekko's `FiniteDuration` may.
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
        let ticks_per_wheel = config
            .get_int("pekko.scheduler.ticks-per-wheel")?
            .requiring_with(
                |ticks| ticks & ticks.wrapping_sub(1) == 0,
                "ticks-per-wheel must be a power of 2",
            )?;
        let (tick_nanos, tick_adjustment_warning) = tick_duration(config, is_windows)?;
        let shutdown_timeout = config.get_millis_duration("pekko.scheduler.shutdown-timeout")?;
        Ok(SchedulerSettings {
            tick_nanos,
            ticks_per_wheel,
            shutdown_timeout_nanos: shutdown_timeout.as_nanos(),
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

    #[test]
    fn the_validation_of_ticks_per_wheel_lets_zero_and_int_min_value_through() {
        // `(ticks & (ticks - 1)) == 0` holds for both (characterisation, AC-SCH-008.1)
        for accepted in ["0", "-2147483648"] {
            let text = format!("pekko.scheduler.ticks-per-wheel = {accepted}");
            assert!(settings_with(&text, false).is_ok(), "{accepted}");
        }
        assert!(settings_with("pekko.scheduler.ticks-per-wheel = -3", false).is_err());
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

    #[test]
    fn a_negative_shutdown_timeout_is_kept_as_pekko_keeps_it() {
        let settings = settings_with("pekko.scheduler.shutdown-timeout = -1s", false).unwrap();
        assert_eq!(settings.shutdown_timeout_nanos, -1_000_000_000);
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

    /// The temporary `dead_code` allowance exists only while the system does not read these settings. The wiring PR (PR-2)
    /// makes `system_from_config.rs` use them, and this test then fails until the attribute is removed.
    #[test]
    fn the_dead_code_allowance_is_removed_once_the_system_reads_the_settings() {
        let allowance = concat!("allow(", "dead_code)");
        let this_module = include_str!("scheduler_settings.rs");
        let system_reads_settings =
            include_str!("system_from_config.rs").contains("SchedulerSettings");
        assert!(
            !(system_reads_settings && this_module.contains(allowance)),
            "remove the dead_code allowance of scheduler_settings.rs: the system reads the settings now"
        );
    }
}
