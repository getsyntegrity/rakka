// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! Cases of the AC-EVT-013.1 oracle (`LoggingAdapterOracle.java`): what the methods of a `LoggingAdapter` hand to its
//! notifications.

use std::cell::{Cell, RefCell};
use std::fmt::{self, Display};
use std::panic::{AssertUnwindSafe, catch_unwind};

use rakka_actor::actor::fault::Throwable;
use rakka_actor::event::{LogLevel, LoggingAdapter};

#[derive(Default)]
struct Recorder {
    disabled: bool,
    calls: RefCell<Vec<String>>,
}

impl Recorder {
    fn record(&self, call: String) {
        self.calls.borrow_mut().push(call);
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

/// An argument that counts how often it is turned into text.
struct Counted<'a>(&'a Cell<usize>);

impl Display for Counted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.set(self.0.get() + 1);
        f.write_str("a")
    }
}

fn illegal_state(message: &str) -> Throwable {
    Throwable::new("java.lang.IllegalStateException", Some(message))
}

fn every_method(log: &Recorder, rendered: &Cell<usize>) {
    let a = Counted(rendered);
    let cause = illegal_state("c");
    log.error("e {}", &[&a]);
    log.error_with_cause(&cause, "e {}", &[&a]);
    log.warning("w {}", &[&a]);
    log.warning_with_cause(&cause, "w {}", &[&a]);
    log.info("i {}", &[&a]);
    log.debug("d {}", &[&a]);
    log.log(LogLevel::ERROR, "l {}", &[&a]);
    log.log(LogLevel::DEBUG, "l {}", &[&a]);
}

fn refused(log: &Recorder, level: i32) {
    let thrown = catch_unwind(AssertUnwindSafe(|| log.notify_log(LogLevel(level), "m")));
    if let Some(thrown) = thrown
        .err()
        .and_then(|payload| payload.downcast::<Throwable>().ok())
    {
        log.record(format!("refused:{}", thrown.message().unwrap_or("null")));
    }
}

type Case = fn(&Recorder, &Cell<usize>);

const CASES: &[(&str, bool, Case)] = &[
    ("LF-ONE", false, |log, _| {
        log.error("One arg message: {}", &[&"the arg"])
    }),
    ("LF-CAUSE", false, |log, _| {
        log.error_with_cause(
            &illegal_state("This state is illegal"),
            "Two args message: {}, {}",
            &[&"an arg", &"another arg"],
        )
    }),
    ("LF-PRIMITIVE-ARRAY", false, |log, _| {
        log.warning("Args as array of primitives: {}, {}, {}", &[&10, &20, &30])
    }),
    ("LF-OBJECT-ARRAY", false, |log, _| {
        log.info(
            "Args as array of objects: {}, {}, {}",
            &[&"A String", &"B", &7],
        )
    }),
    ("LF-FOUR", false, |log, _| {
        log.debug("Four args message: {}, {}, {}, {}", &[&1, &2, &3, &4])
    }),
    ("LF-LEFT", false, |log, _| {
        log.error("a {} b", &[&1, &2, &3])
    }),
    ("LF-LEFT-NO-PLACEHOLDER", false, |log, _| {
        log.info("none", &[&"x"])
    }),
    ("LF-LEFT-ARRAY", false, |log, _| {
        log.warning("{}!", &[&1, &2])
    }),
    ("LF-FEW", false, |log, _| {
        log.info("{} and {} and {}", &[&"a"])
    }),
    ("LF-NO-ARGS", false, |log, _| log.info("keeps {}", &[])),
    ("LF-EMPTY-ARRAY", false, |log, _| log.info("keeps {}", &[])),
    ("LF-NOT-RESCANNED", false, |log, _| {
        log.info("{}-{}", &[&"{}", &"b"])
    }),
    ("LF-BRACES", false, |log, _| {
        log.info("{ } {{}} } {", &[&"x"])
    }),
    ("LF-WARNING-CAUSE", false, |log, _| {
        log.warning_with_cause(&illegal_state("c"), "w {}", &[&1])
    }),
    ("LF-DISABLED", true, every_method),
    ("LF-ENABLED", false, every_method),
    ("LF-LEVELS", false, |log, _| {
        for level in [1, 2, 3, 4, i32::MIN, 7] {
            log.record(format!("enabled:{}", log.is_enabled(LogLevel(level))));
            log.log(LogLevel(level), "level {}", &[&level]);
        }
    }),
    ("LF-NOTIFY-UNSUPPORTED", false, |log, _| {
        for level in [i32::MIN, 7, 0] {
            refused(log, level);
        }
    }),
    ("LF-NOTIFY-DISABLED", true, |log, _| {
        for level in 1..=4 {
            log.notify_log(LogLevel(level), "m");
        }
    }),
];

pub fn rust_lines() -> Vec<(String, String)> {
    CASES
        .iter()
        .map(|(id, disabled, case)| {
            let log = Recorder {
                disabled: *disabled,
                ..Recorder::default()
            };
            let rendered = Cell::new(0);
            case(&log, &rendered);
            let calls = log.calls.borrow().join("|");
            let line = format!("{id} -> ok [{calls}] rendered={}", rendered.get());
            ((*id).to_owned(), line)
        })
        .collect()
}
