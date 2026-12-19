// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! `LogLevel` and `LoggingAdapter`: the `{}` templates of the logging API.

use std::error::Error;
use std::fmt::{self, Display, Write as _};

/// The level given to `notifyLog` is none of the four (Pekko's `IllegalArgumentException("Unsupported log level [...]")`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedLogLevel(pub LogLevel);

impl fmt::Display for UnsupportedLogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unsupported log level [{}]", self.0)
    }
}

impl Error for UnsupportedLogLevel {}

/// `Logging.LogLevel`: a greater number is a more detailed level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LogLevel(pub i32);

impl LogLevel {
    /// `Logging.ErrorLevel`
    pub const ERROR: LogLevel = LogLevel(1);
    /// `Logging.WarningLevel`
    pub const WARNING: LogLevel = LogLevel(2);
    /// `Logging.InfoLevel`
    pub const INFO: LogLevel = LogLevel(3);
    /// `Logging.DebugLevel`
    pub const DEBUG: LogLevel = LogLevel(4);
    /// `Logging.OffLevel`: no event has it.
    pub const OFF: LogLevel = LogLevel(i32::MIN);
}

/// `LogLevel(<n>)`, Scala's text of the case class.
impl Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LogLevel({})", self.0)
    }
}

/// `LoggingAdapter.format`: each `{}` of `template`, from left to right, takes the next argument. Placeholders without an
/// argument stay as they are; arguments without a placeholder are counted at the end.
pub fn format_log_template(template: &str, args: &[&dyn Display]) -> String {
    let mut text = String::new();
    let mut rest = template;
    for (taken, arg) in args.iter().enumerate() {
        let Some((before, after)) = rest.split_once("{}") else {
            let left = args.len() - taken;
            let _ = write!(text, "{rest} WARNING arguments left: {left}");
            return text;
        };
        // a `Display` that fails leaves what it wrote, as a `toString` that returns part of a text would
        let _ = write!(text, "{before}{arg}");
        rest = after;
    }
    text.push_str(rest);
    text
}

/// `org.apache.pekko.event.LoggingAdapter`: an implementation says which levels are enabled and takes the finished messages;
/// the provided methods build them. A template is formatted only if its level is enabled.
///
/// Pekko overloads each method for one to four arguments and expands a single `Array` argument; here the arguments are a
/// slice of any length (Q-EVT-3). The `log_error!`, `log_warning!`, `log_info!` and `log_debug!` macros build the slice.
pub trait LoggingAdapter {
    /// `isErrorEnabled`
    fn is_error_enabled(&self) -> bool;
    /// `isWarningEnabled`
    fn is_warning_enabled(&self) -> bool;
    /// `isInfoEnabled`
    fn is_info_enabled(&self) -> bool;
    /// `isDebugEnabled`
    fn is_debug_enabled(&self) -> bool;

    /// `notifyError(message)`; not called when errors are disabled.
    fn notify_error(&self, message: &str);
    /// `notifyError(cause, message)`
    fn notify_error_with_cause(&self, cause: &(dyn Error + 'static), message: &str);
    /// `notifyWarning(message)`
    fn notify_warning(&self, message: &str);
    /// `notifyWarning(cause, message)`: unless an adapter takes the causes of warnings, the message alone.
    fn notify_warning_with_cause(&self, cause: &(dyn Error + 'static), message: &str) {
        let _ = cause;
        self.notify_warning(message);
    }
    /// `notifyInfo(message)`
    fn notify_info(&self, message: &str);
    /// `notifyDebug(message)`
    fn notify_debug(&self, message: &str);

    /// `error(template, args..)`
    fn error(&self, template: &str, args: &[&dyn Display]) {
        if self.is_error_enabled() {
            self.notify_error(&format_log_template(template, args));
        }
    }
    /// `error(cause, template, args..)`
    fn error_with_cause(
        &self,
        cause: &(dyn Error + 'static),
        template: &str,
        args: &[&dyn Display],
    ) {
        if self.is_error_enabled() {
            self.notify_error_with_cause(cause, &format_log_template(template, args));
        }
    }
    /// `warning(template, args..)`
    fn warning(&self, template: &str, args: &[&dyn Display]) {
        if self.is_warning_enabled() {
            self.notify_warning(&format_log_template(template, args));
        }
    }
    /// `warning(cause, template, args..)`
    fn warning_with_cause(
        &self,
        cause: &(dyn Error + 'static),
        template: &str,
        args: &[&dyn Display],
    ) {
        if self.is_warning_enabled() {
            self.notify_warning_with_cause(cause, &format_log_template(template, args));
        }
    }
    /// `info(template, args..)`
    fn info(&self, template: &str, args: &[&dyn Display]) {
        if self.is_info_enabled() {
            self.notify_info(&format_log_template(template, args));
        }
    }
    /// `debug(template, args..)`
    fn debug(&self, template: &str, args: &[&dyn Display]) {
        if self.is_debug_enabled() {
            self.notify_debug(&format_log_template(template, args));
        }
    }

    /// `isEnabled(level)`: false for a level that is none of the four.
    fn is_enabled(&self, level: LogLevel) -> bool {
        match level {
            LogLevel::ERROR => self.is_error_enabled(),
            LogLevel::WARNING => self.is_warning_enabled(),
            LogLevel::INFO => self.is_info_enabled(),
            LogLevel::DEBUG => self.is_debug_enabled(),
            _ => false,
        }
    }

    /// `log(level, template, args..)`
    ///
    /// # Errors
    ///
    /// [`UnsupportedLogLevel`] when the adapter enables a level that is none of the four.
    fn log(
        &self,
        level: LogLevel,
        template: &str,
        args: &[&dyn Display],
    ) -> Result<(), UnsupportedLogLevel> {
        if self.is_enabled(level) {
            return self.notify_log(level, &format_log_template(template, args));
        }
        Ok(())
    }

    /// `notifyLog(level, message)`.
    ///
    /// # Errors
    ///
    /// [`UnsupportedLogLevel`] for a level that is none of the four (Q-EVT-13).
    fn notify_log(&self, level: LogLevel, message: &str) -> Result<(), UnsupportedLogLevel> {
        if !(LogLevel::ERROR..=LogLevel::DEBUG).contains(&level) {
            return Err(UnsupportedLogLevel(level));
        }
        if self.is_enabled(level) {
            match level {
                LogLevel::ERROR => self.notify_error(message),
                LogLevel::WARNING => self.notify_warning(message),
                LogLevel::INFO => self.notify_info(message),
                _ => self.notify_debug(message),
            }
        }
        Ok(())
    }
}

/// The shared body of the logging macros.
#[doc(hidden)]
#[macro_export]
macro_rules! log_with {
    ($method:ident, $log:expr, $template:expr $(, $arg:expr)* $(,)?) => {{
        use $crate::event::LoggingAdapter as _;
        $log.$method($template, &[$(&$arg as &dyn ::std::fmt::Display),*])
    }};
}

/// `log.error(template, args..)` of a [`LoggingAdapter`](crate::event::LoggingAdapter).
#[macro_export]
macro_rules! log_error {
    ($($all:tt)*) => { $crate::log_with!(error, $($all)*) };
}

/// `log.warning(template, args..)`
#[macro_export]
macro_rules! log_warning {
    ($($all:tt)*) => { $crate::log_with!(warning, $($all)*) };
}

/// `log.info(template, args..)`
#[macro_export]
macro_rules! log_info {
    ($($all:tt)*) => { $crate::log_with!(info, $($all)*) };
}

/// `log.debug(template, args..)`
#[macro_export]
macro_rules! log_debug {
    ($($all:tt)*) => { $crate::log_with!(debug, $($all)*) };
}

#[cfg(test)]
mod tests;
