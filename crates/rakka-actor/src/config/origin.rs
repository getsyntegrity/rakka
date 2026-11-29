// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/Helpers.scala and actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
// Original implementation: the HOCON behaviour was measured against Typesafe Config 1.4.9 (Apache-2.0, the library Pekko uses) with the oracle; none of its code was copied.
//! Where a value comes from (Q-CFG-15 (a)): its text is the description error messages and renders show.

use std::fmt;

/// The origin of a value. The file of an application configuration is not tracked (AC-CFG-001).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Origin {
    /// A 1-based line of the parsed text.
    Line(u32),
    /// The value of an environment variable.
    Env,
}

impl Origin {
    /// The text line (1 when there is none), for the messages that only name a line.
    pub(crate) fn first_line(&self) -> u32 {
        match self {
            Origin::Line(line) => *line,
            Origin::Env => 1,
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Origin::Line(line) => write!(f, "String: {line}"),
            Origin::Env => f.write_str("env variables"),
        }
    }
}
