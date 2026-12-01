// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala (Apache-2.0).
//! The failures of the serialization module: the Java class Pekko throws and its message.

use std::error::Error;
use std::fmt;

use crate::config::{ConfigError, ConfigErrorKind};

/// A serialization failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerializationError {
    java_class: &'static str,
    message: String,
}

impl SerializationError {
    /// A failure that Pekko reports as an exception of class `java_class`.
    pub fn new(java_class: &'static str, message: impl Into<String>) -> Self {
        Self {
            java_class,
            message: message.into(),
        }
    }

    /// `java.io.NotSerializableException`: what a serializer returns for a manifest or a message it does not know.
    pub fn not_serializable(message: impl Into<String>) -> Self {
        Self::new("java.io.NotSerializableException", message)
    }

    /// `java.lang.IllegalArgumentException`.
    pub fn illegal_argument(message: impl Into<String>) -> Self {
        Self::new("java.lang.IllegalArgumentException", message)
    }

    /// `java.lang.ClassNotFoundException` for a name that is not declared or registered (Q-X-2).
    pub fn class_not_found(name: impl Into<String>) -> Self {
        Self::new("java.lang.ClassNotFoundException", name)
    }

    /// The Java class of the exception.
    pub fn java_class(&self) -> &'static str {
        self.java_class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for SerializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.java_class, self.message)
    }
}

impl Error for SerializationError {}

impl From<ConfigError> for SerializationError {
    fn from(error: ConfigError) -> Self {
        let java_class = match error.kind() {
            ConfigErrorKind::Missing => "com.typesafe.config.ConfigException$Missing",
            ConfigErrorKind::WrongType => "com.typesafe.config.ConfigException$WrongType",
            ConfigErrorKind::Null => "com.typesafe.config.ConfigException$Null",
            ConfigErrorKind::BadValue => "com.typesafe.config.ConfigException$BadValue",
            _ => "com.typesafe.config.ConfigException",
        };
        Self::new(java_class, error.message())
    }
}
