// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala (Apache-2.0).
//! Integration (AC-SCH-008.1, AC-SCH-008.2): `pekko.scheduler.*` reaches the wheel of a real `ActorSystem`. The system is
//! created from a `Config`, so the validation of the settings runs before any thread starts, and the tick of the scheduler of
//! the system decides how far a delay may be.

use std::time::Duration;

use rakka_actor::actor::system::ActorSystem;
use rakka_actor::actor::{CreateError, ErrorClass};
use rakka_actor::config::Config;

const WAIT_LIMIT: Duration = Duration::from_secs(10);

fn create(overrides: &str) -> Result<ActorSystem, CreateError> {
    ActorSystem::create_from_config("sched", Config::parse_string(overrides).unwrap())
}

fn creation_error(overrides: &str) -> CreateError {
    match create(overrides) {
        Ok(_) => panic!("the system must not start"),
        Err(error) => error,
    }
}

#[test]
fn a_ticks_per_wheel_that_is_not_a_power_of_two_stops_the_system_from_starting() {
    let error = creation_error("pekko.scheduler.ticks-per-wheel = 3");
    assert_eq!(error.simple_class_name(), "IllegalArgumentException");
    assert_eq!(
        error.message(),
        "requirement failed: ticks-per-wheel must be a power of 2"
    );
}

#[test]
fn a_tick_duration_under_the_minimum_stops_the_system_from_starting() {
    let error = creation_error("pekko.scheduler.tick-duration = 1ns");
    assert_eq!(error.simple_class_name(), "IllegalArgumentException");
    assert_eq!(
        error.message(),
        "requirement failed: minimum supported pekko.scheduler.tick-duration is 1ms"
    );
}

/// Q-SCH-6 and Q-SCH-7 (accepted by the Owner): Pekko starts with these settings and ends with a scheduler that never runs a
/// delayed task (0 and Int.MinValue) or whose `close()` fails (negative timeout). Rakka refuses to start.
#[test]
fn settings_that_leave_pekko_with_a_broken_scheduler_stop_the_system_from_starting() {
    let cases = [
        (
            "pekko.scheduler.ticks-per-wheel = 0",
            "requirement failed: ticks-per-wheel must be greater than 0, but is [0]",
        ),
        (
            "pekko.scheduler.ticks-per-wheel = -2147483648",
            "requirement failed: ticks-per-wheel must be greater than 0, but is [-2147483648]",
        ),
        (
            "pekko.scheduler.shutdown-timeout = -1s",
            "requirement failed: shutdown-timeout must not be negative, but is [-1000] ms",
        ),
    ];
    for (overrides, message) in cases {
        let error = creation_error(overrides);
        assert_eq!(error.simple_class_name(), "IllegalArgumentException");
        assert_eq!(error.message(), message, "{overrides}");
    }
}

#[test]
fn the_configured_tick_duration_sets_the_longest_delay_of_the_scheduler() {
    let system = create("pekko.scheduler.tick-duration = 1ms").unwrap();
    let root = system.dead_letters();
    let schedule = |seconds| {
        system
            .scheduler()
            .schedule_once(Duration::from_secs(seconds), &root, "later", None)
    };
    assert_eq!(system.scheduler().max_frequency(), 1000.0);
    let accepted = schedule(2_147_483).unwrap();
    assert!(accepted.cancel());
    let error = schedule(2_147_484).unwrap_err();
    assert_eq!(error.class(), ErrorClass::IllegalArgument);
    assert_eq!(
        error.message(),
        "Task scheduled with [2147484] seconds delay, which is too far in future, maximum delay is [2147482] seconds"
    );
    system
        .terminate()
        .wait(WAIT_LIMIT)
        .expect("terminated")
        .unwrap();
}
