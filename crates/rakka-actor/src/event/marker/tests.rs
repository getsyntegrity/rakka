// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala and actor-tests/src/test/scala/org/apache/pekko/event/MarkerLoggingSpec.scala (Apache-2.0).
use std::cell::RefCell;

use super::*;

#[derive(Debug)]
struct Boom(&'static str);
impl std::fmt::Display for Boom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Boom {}
use crate::event::LoggingAdapter;

/// A marker adapter that records what it is notified of; `enabled` decides every level.
struct Recorder {
    enabled: bool,
    calls: RefCell<Vec<String>>,
}

impl Recorder {
    fn new(enabled: bool) -> Self {
        Recorder {
            enabled,
            calls: RefCell::new(Vec::new()),
        }
    }
    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
    fn record(&self, call: String) {
        self.calls.borrow_mut().push(call);
    }
}

impl LoggingAdapter for Recorder {
    fn is_error_enabled(&self) -> bool {
        self.enabled
    }
    fn is_warning_enabled(&self) -> bool {
        self.enabled
    }
    fn is_info_enabled(&self) -> bool {
        self.enabled
    }
    fn is_debug_enabled(&self) -> bool {
        self.enabled
    }
    fn notify_error(&self, _message: &str) {}
    fn notify_error_with_cause(&self, _cause: &(dyn std::error::Error + 'static), _message: &str) {}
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
        cause: &(dyn std::error::Error + 'static),
        message: &str,
    ) {
        self.record(format!("error({marker},{cause}):{message}"));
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

#[test]
fn a_marker_without_properties_prints_an_empty_map() {
    assert_eq!(LogMarker::new("m").to_string(), "LogMarker(m,Map())");
}

#[test]
fn a_marker_prints_its_properties_in_insertion_order_as_scala_maps_do() {
    let marker = LogMarker::with_properties("m", [("b", "2"), ("a", "1")]);
    assert_eq!(marker.to_string(), "LogMarker(m,Map(b -> 2, a -> 1))");
}

#[test]
fn the_security_marker_is_named_security_and_has_no_properties() {
    let security = LogMarker::security();
    assert_eq!(security.name(), "SECURITY");
    assert!(security.properties().is_empty());
}

#[test]
fn the_dead_letter_marker_carries_the_message_class() {
    let marker = actor_log_marker_dead_letter("com.acme.Msg");
    assert_eq!(marker.name(), "pekkoDeadLetter");
    assert_eq!(
        marker.properties(),
        [("pekkoMessageClass".to_owned(), "com.acme.Msg".to_owned())]
    );
    assert_eq!(
        marker.to_string(),
        "LogMarker(pekkoDeadLetter,Map(pekkoMessageClass -> com.acme.Msg))"
    );
}

#[test]
fn each_level_hands_the_marker_and_the_formatted_message_to_its_notification() {
    let log = Recorder::new(true);
    let security = LogMarker::security();
    log.error_marked(&security, "e {}", &[&1]);
    log.warning_marked(&security, "w {}", &[&2]);
    log.info_marked(&security, "i {} {}", &[&3, &4]);
    log.debug_marked(&security, "d", &[]);
    assert_eq!(
        log.calls(),
        [
            "error(LogMarker(SECURITY,Map())):e 1",
            "warning(LogMarker(SECURITY,Map())):w 2",
            "info(LogMarker(SECURITY,Map())):i 3 4",
            "debug(LogMarker(SECURITY,Map())):d",
        ]
    );
}

#[test]
fn an_error_with_a_marker_keeps_its_cause() {
    let log = Recorder::new(true);
    let cause = Boom("Security Exception");
    log.error_marked_with_cause(&LogMarker::security(), &cause, "crash {}", &[&"now"]);
    assert_eq!(
        log.calls(),
        ["error(LogMarker(SECURITY,Map()),Security Exception):crash now"]
    );
}

#[test]
fn a_disabled_level_notifies_nothing_and_does_not_format() {
    struct Exploding;
    impl std::fmt::Display for Exploding {
        fn fmt(&self, _: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            panic!("formatted although disabled");
        }
    }
    let log = Recorder::new(false);
    let security = LogMarker::security();
    let cause = Boom("c");
    log.error_marked(&security, "{}", &[&Exploding]);
    log.error_marked_with_cause(&security, &cause, "{}", &[&Exploding]);
    log.warning_marked(&security, "{}", &[&Exploding]);
    log.info_marked(&security, "{}", &[&Exploding]);
    log.debug_marked(&security, "{}", &[&Exploding]);
    assert!(log.calls().is_empty());
}

#[test]
fn the_marker_aware_levels_follow_the_plain_ones_unless_an_adapter_decides_otherwise() {
    let marker = LogMarker::new("m");
    for enabled in [true, false] {
        let log = Recorder::new(enabled);
        assert_eq!(log.is_error_enabled_for(&marker), enabled);
        assert_eq!(log.is_warning_enabled_for(&marker), enabled);
        assert_eq!(log.is_info_enabled_for(&marker), enabled);
        assert_eq!(log.is_debug_enabled_for(&marker), enabled);
    }
}
