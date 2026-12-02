// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala and actor/src/main/scala/org/apache/pekko/actor/ActorLogMarker.scala (Apache-2.0).
//! `LogMarker`, `ActorLogMarker` and `MarkerLoggingAdapter`: the markers a log statement can carry.

use std::fmt::{self, Display};

use crate::actor::fault::Throwable;
use crate::event::LoggingAdapter;
use crate::event::format_log_template;

/// `Logging.LogMarker`: a name and properties that a logging backend can pick up to mark a statement as special.
///
/// Pekko's properties are a Scala `Map[String, Any]`; here each value is its text. The properties keep the order they were
/// given in. That is Pekko's text for up to four entries. For more than four entries Pekko prints its hash order and this
/// type does NOT reproduce it: that difference is an open, proposed decision and the row stays partial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogMarker {
    name: String,
    properties: Vec<(String, String)>,
}

impl LogMarker {
    /// `LogMarker.MessageClass` key of `LogMarker.Properties`.
    pub const MESSAGE_CLASS_PROPERTY: &'static str = "pekkoMessageClass";

    /// `LogMarker(name)`
    pub fn new(name: &str) -> Self {
        LogMarker {
            name: name.to_owned(),
            properties: Vec::new(),
        }
    }

    /// `LogMarker(name, properties)`
    pub fn with_properties<'a>(
        name: &str,
        properties: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        LogMarker {
            name: name.to_owned(),
            properties: properties
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect(),
        }
    }

    /// `LogMarker.Security`: the marker named `SECURITY`.
    pub fn security() -> Self {
        LogMarker::new("SECURITY")
    }

    /// `name`
    pub fn name(&self) -> &str {
        &self.name
    }

    /// `properties`
    pub fn properties(&self) -> &[(String, String)] {
        &self.properties
    }
}

/// `LogMarker(<name>,<properties>)`, Scala's text of the class with the text of its `Map`.
impl Display for LogMarker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LogMarker({},Map(", self.name)?;
        for (index, (key, value)) in self.properties.iter().enumerate() {
            if index > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{key} -> {value}")?;
        }
        f.write_str("))")
    }
}

/// `ActorLogMarker.deadLetter(messageClass)`: the marker `pekkoDeadLetter` with the property `pekkoMessageClass`.
pub fn actor_log_marker_dead_letter(message_class: &str) -> LogMarker {
    LogMarker::with_properties(
        "pekkoDeadLetter",
        [(LogMarker::MESSAGE_CLASS_PROPERTY, message_class)],
    )
}

/// `org.apache.pekko.event.MarkerLoggingAdapter`: a [`LoggingAdapter`] whose statements carry a [`LogMarker`].
///
/// An implementation takes the finished messages in the `notify_*_marked` methods (Pekko publishes an `Error`, `Warning`,
/// `Info` or `Debug` event with the marker there). Like in Pekko only errors take a cause, and a template is formatted only
/// if its level is enabled for the marker.
pub trait MarkerLoggingAdapter: LoggingAdapter {
    /// `isErrorEnabled(marker)`: the plain level unless the adapter's filter looks at the marker.
    fn is_error_enabled_for(&self, marker: &LogMarker) -> bool {
        let _ = marker;
        self.is_error_enabled()
    }
    /// `isWarningEnabled(marker)`
    fn is_warning_enabled_for(&self, marker: &LogMarker) -> bool {
        let _ = marker;
        self.is_warning_enabled()
    }
    /// `isInfoEnabled(marker)`
    fn is_info_enabled_for(&self, marker: &LogMarker) -> bool {
        let _ = marker;
        self.is_info_enabled()
    }
    /// `isDebugEnabled(marker)`
    fn is_debug_enabled_for(&self, marker: &LogMarker) -> bool {
        let _ = marker;
        self.is_debug_enabled()
    }

    /// The error of `error(marker, message)`.
    fn notify_error_marked(&self, marker: &LogMarker, message: &str);
    /// The error of `error(marker, cause, message)`.
    fn notify_error_marked_with_cause(&self, marker: &LogMarker, cause: &Throwable, message: &str);
    /// The warning of `warning(marker, message)`.
    fn notify_warning_marked(&self, marker: &LogMarker, message: &str);
    /// The info of `info(marker, message)`.
    fn notify_info_marked(&self, marker: &LogMarker, message: &str);
    /// The debug of `debug(marker, message)`.
    fn notify_debug_marked(&self, marker: &LogMarker, message: &str);

    /// `error(marker, template, args..)`
    fn error_marked(&self, marker: &LogMarker, template: &str, args: &[&dyn Display]) {
        if self.is_error_enabled_for(marker) {
            self.notify_error_marked(marker, &format_log_template(template, args));
        }
    }
    /// `error(marker, cause, template, args..)`
    fn error_marked_with_cause(
        &self,
        marker: &LogMarker,
        cause: &Throwable,
        template: &str,
        args: &[&dyn Display],
    ) {
        if self.is_error_enabled_for(marker) {
            self.notify_error_marked_with_cause(
                marker,
                cause,
                &format_log_template(template, args),
            );
        }
    }
    /// `warning(marker, template, args..)`
    fn warning_marked(&self, marker: &LogMarker, template: &str, args: &[&dyn Display]) {
        if self.is_warning_enabled_for(marker) {
            self.notify_warning_marked(marker, &format_log_template(template, args));
        }
    }
    /// `info(marker, template, args..)`
    fn info_marked(&self, marker: &LogMarker, template: &str, args: &[&dyn Display]) {
        if self.is_info_enabled_for(marker) {
            self.notify_info_marked(marker, &format_log_template(template, args));
        }
    }
    /// `debug(marker, template, args..)`
    fn debug_marked(&self, marker: &LogMarker, template: &str, args: &[&dyn Display]) {
        if self.is_debug_enabled_for(marker) {
            self.notify_debug_marked(marker, &format_log_template(template, args));
        }
    }
}

#[cfg(test)]
mod tests;
