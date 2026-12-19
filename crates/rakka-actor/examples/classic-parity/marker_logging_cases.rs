// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala and actor/src/main/scala/org/apache/pekko/actor/ActorLogMarker.scala (Apache-2.0).
//! Cases of the AC-EVT-015 oracle (`MarkerLoggingOracle.java`): what a `MarkerLoggingAdapter` notifies, per level and marker.

use std::cell::RefCell;
use std::error::Error;

use crate::jvm_view::{Thrown, class_of};
use rakka_actor::event::{
    LogLevel, LogMarker, LoggingAdapter, MarkerLoggingAdapter, actor_log_marker_dead_letter,
};

/// An adapter whose levels follow `level` (a greater number is more detailed) and that records what it is notified of.
struct Recorder {
    level: LogLevel,
    calls: RefCell<Vec<String>>,
}

impl Recorder {
    fn record(&self, call: String) {
        self.calls.borrow_mut().push(call);
    }
    fn enabled(&self, level: LogLevel) -> bool {
        self.level >= level
    }
}

impl LoggingAdapter for Recorder {
    fn is_error_enabled(&self) -> bool {
        self.enabled(LogLevel::ERROR)
    }
    fn is_warning_enabled(&self) -> bool {
        self.enabled(LogLevel::WARNING)
    }
    fn is_info_enabled(&self) -> bool {
        self.enabled(LogLevel::INFO)
    }
    fn is_debug_enabled(&self) -> bool {
        self.enabled(LogLevel::DEBUG)
    }
    fn notify_error(&self, _message: &str) {}
    fn notify_error_with_cause(&self, _cause: &(dyn Error + 'static), _message: &str) {}
    fn notify_warning(&self, _message: &str) {}
    fn notify_info(&self, _message: &str) {}
    fn notify_debug(&self, _message: &str) {}
}

impl MarkerLoggingAdapter for Recorder {
    fn notify_error_marked(&self, marker: &LogMarker, message: &str) {
        self.record(format!("error({marker}):{message}"));
    }
    fn notify_error_marked_with_cause(
        &self,
        marker: &LogMarker,
        cause: &(dyn Error + 'static),
        message: &str,
    ) {
        self.record(format!("error({marker},{}):{message}", class_of(cause)));
    }
    fn notify_warning_marked(&self, marker: &LogMarker, message: &str) {
        self.record(format!("warning({marker}):{message}"));
    }
    fn notify_info_marked(&self, marker: &LogMarker, message: &str) {
        self.record(format!("info({marker}):{message}"));
    }
    fn notify_debug_marked(&self, marker: &LogMarker, message: &str) {
        self.record(format!("debug({marker}):{message}"));
    }
}

fn illegal_state(message: &str) -> Thrown {
    Thrown::new("java.lang.IllegalStateException", Some(message))
}

fn every_level(log: &Recorder) {
    let security = LogMarker::security();
    log.error_marked(&security, "e {}", &[&1]);
    log.warning_marked(&security, "w {}", &[&2]);
    log.info_marked(&security, "i {} {}", &[&3, &4]);
    log.debug_marked(&security, "d", &[]);
}

type Case = fn(&Recorder);

const CASES: &[(&str, LogLevel, Case)] = &[
    ("ML-SECURITY-INFO", LogLevel::INFO, |log| {
        log.info_marked(&LogMarker::security(), "This is a security problem", &[])
    }),
    ("ML-ERROR-CAUSE", LogLevel::INFO, |log| {
        log.error_marked_with_cause(
            &LogMarker::security(),
            &illegal_state("Security Exception"),
            "this is a security crash",
            &[],
        )
    }),
    ("ML-ERROR-CAUSE-TEMPLATE", LogLevel::INFO, |log| {
        log.error_marked_with_cause(
            &LogMarker::security(),
            &illegal_state("c"),
            "crash {} {}",
            &[&"a", &"b"],
        )
    }),
    ("ML-ARRAY-ARGUMENT", LogLevel::INFO, |log| {
        log.info_marked(&LogMarker::security(), "{} {} {}", &[&"a", &"b", &"c"])
    }),
    ("ML-ARGUMENTS-LEFT", LogLevel::INFO, |log| {
        log.info_marked(&LogMarker::security(), "a", &[&1, &2])
    }),
    ("ML-NO-ARGUMENTS", LogLevel::INFO, |log| {
        log.info_marked(&LogMarker::security(), "keeps {}", &[])
    }),
    ("ML-EVERY-LEVEL", LogLevel::DEBUG, every_level),
    ("ML-LEVEL-INFO", LogLevel::INFO, every_level),
    ("ML-LEVEL-ERROR", LogLevel::ERROR, every_level),
    ("ML-LEVEL-OFF", LogLevel::OFF, |log| {
        every_level(log);
        log.error_marked_with_cause(&LogMarker::security(), &illegal_state("c"), "crash", &[]);
    }),
    ("ML-PROPERTIES", LogLevel::INFO, |log| {
        let marker = LogMarker::with_properties("custom", [("b", "2"), ("a", "1")]);
        log.info_marked(&marker, "with properties", &[])
    }),
    ("ML-NO-PROPERTIES", LogLevel::INFO, |log| {
        log.info_marked(&LogMarker::new("plain"), "no properties", &[])
    }),
    ("ML-DEAD-LETTER", LogLevel::INFO, |log| {
        log.info_marked(
            &actor_log_marker_dead_letter("com.acme.Msg"),
            "dead letter",
            &[],
        )
    }),
];

pub fn rust_lines() -> Vec<(String, String)> {
    CASES
        .iter()
        .map(|(id, level, case)| {
            let log = Recorder {
                level: *level,
                calls: RefCell::new(Vec::new()),
            };
            case(&log);
            let line = format!("{id} -> ok [{}]", log.calls.borrow().join("|"));
            ((*id).to_owned(), line)
        })
        .collect()
}
