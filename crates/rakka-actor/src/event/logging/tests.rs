// Derived from Apache Pekko 2.0.0 actor-tests/src/test/java/org/apache/pekko/event/LoggingAdapterTest.java and actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
use std::cell::{Cell, RefCell};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::actor::fault::Throwable;

/// A `LoggingAdapter` that records what it is notified of.
#[derive(Default)]
struct Recorder {
    disabled: bool,
    calls: RefCell<Vec<String>>,
}

impl Recorder {
    fn record(&self, call: String) {
        self.calls.borrow_mut().push(call);
    }
    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl LoggingAdapter for Recorder {
    fn is_error_enabled(&self) -> bool {
        !self.disabled
    }
    fn is_warning_enabled(&self) -> bool {
        !self.disabled
    }
    fn is_info_enabled(&self) -> bool {
        !self.disabled
    }
    fn is_debug_enabled(&self) -> bool {
        !self.disabled
    }
    fn notify_error(&self, message: &str) {
        self.record(format!("error:{message}"));
    }
    fn notify_error_with_cause(&self, cause: &Throwable, message: &str) {
        self.record(format!("error({}):{message}", cause.class()));
    }
    fn notify_warning(&self, message: &str) {
        self.record(format!("warning:{message}"));
    }
    fn notify_info(&self, message: &str) {
        self.record(format!("info:{message}"));
    }
    fn notify_debug(&self, message: &str) {
        self.record(format!("debug:{message}"));
    }
}

#[test]
fn each_placeholder_takes_the_next_argument_and_the_rest_stays_literal() {
    for (template, args, expected) in [
        (
            "{}, {}, {}, {}, {}",
            vec!["1", "2", "3", "4", "5"],
            "1, 2, 3, 4, 5",
        ),
        ("{} and {} and {}", vec!["a"], "a and {} and {}"),
        ("keeps {}", vec![], "keeps {}"),
        ("{}-{}", vec!["{}", "b"], "{}-b"),
        ("{ } {{}} } {", vec!["x"], "{ } {x} } {"),
        (
            "a {} b",
            vec!["1", "2", "3"],
            "a 1 b WARNING arguments left: 2",
        ),
        ("none", vec!["x"], "none WARNING arguments left: 1"),
    ] {
        let args: Vec<&dyn fmt::Display> = args.iter().map(|a| a as &dyn fmt::Display).collect();
        assert_eq!(format_log_template(template, &args), expected, "{template}");
    }
}

#[test]
fn every_level_formats_its_template_and_hands_it_to_its_own_notification() {
    let log = Recorder::default();
    let cause = Throwable::new("java.lang.IllegalStateException", Some("c"));

    log.error("e {}", &[&1]);
    log.error_with_cause(&cause, "e {}", &[&2]);
    log.warning("w {}", &[&3]);
    log.warning_with_cause(&cause, "w {}", &[&4]);
    log.info("i {}", &[&5]);
    log.debug("d {}", &[&6]);

    assert_eq!(
        log.calls(),
        [
            "error:e 1",
            "error(java.lang.IllegalStateException):e 2",
            "warning:w 3",
            // an adapter that does not take causes of warnings gets the message alone
            "warning:w 4",
            "info:i 5",
            "debug:d 6",
        ]
    );
}

struct Counted<'a>(&'a Cell<usize>);
impl fmt::Display for Counted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.set(self.0.get() + 1);
        f.write_str("a")
    }
}

#[test]
fn a_disabled_level_formats_nothing_and_notifies_nothing() {
    let log = Recorder {
        disabled: true,
        ..Recorder::default()
    };
    let rendered = Cell::new(0);
    let a = Counted(&rendered);
    let cause = Throwable::new("java.lang.IllegalStateException", None);

    log.error("{}", &[&a]);
    log.error_with_cause(&cause, "{}", &[&a]);
    log.warning("{}", &[&a]);
    log.warning_with_cause(&cause, "{}", &[&a]);
    log.info("{}", &[&a]);
    log.debug("{}", &[&a]);
    log.log(LogLevel::ERROR, "{}", &[&a]);
    for level in 1..=4 {
        log.notify_log(LogLevel(level), "m");
    }

    assert_eq!(log.calls(), Vec::<String>::new());
    assert_eq!(rendered.get(), 0);
}

#[test]
fn a_level_chosen_at_run_time_is_enabled_only_if_it_is_one_of_the_four() {
    let log = Recorder::default();
    let levels = [
        LogLevel::ERROR,
        LogLevel::WARNING,
        LogLevel::INFO,
        LogLevel::DEBUG,
        LogLevel::OFF,
        LogLevel(7),
    ];

    let enabled: Vec<bool> = levels.iter().map(|l| log.is_enabled(*l)).collect();
    for level in levels {
        log.log(level, "level {}", &[&level.0]);
    }

    assert_eq!(enabled, [true, true, true, true, false, false]);
    assert_eq!(
        log.calls(),
        [
            "error:level 1",
            "warning:level 2",
            "info:level 3",
            "debug:level 4"
        ]
    );
}

#[test]
fn notifying_a_level_that_is_none_of_the_four_is_an_illegal_argument() {
    let log = Recorder::default();
    for (level, text) in [
        (LogLevel::OFF, "LogLevel(-2147483648)"),
        (LogLevel(7), "LogLevel(7)"),
    ] {
        let thrown = catch_unwind(AssertUnwindSafe(|| log.notify_log(level, "m"))).unwrap_err();
        let thrown = thrown.downcast_ref::<Throwable>().expect("a Throwable");
        assert_eq!(thrown.class(), "java.lang.IllegalArgumentException");
        assert_eq!(
            thrown.message(),
            Some(format!("Unsupported log level [{text}]").as_str())
        );
    }
    assert!(log.calls().is_empty());
}

#[test]
fn the_macros_take_the_arguments_of_a_template_by_value_or_reference() {
    let log = Recorder::default();
    let name = String::from("n");

    log_error!(log, "e {} {}", name, 1);
    log_warning!(log, "w");
    log_info!(log, "i {}", name,);
    log_debug!(&log, "d {}", 2);

    assert_eq!(
        log.calls(),
        ["error:e n 1", "warning:w", "info:i n", "debug:d 2"]
    );
}
