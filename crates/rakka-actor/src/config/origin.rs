// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/Helpers.scala and actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
// Original implementation: the HOCON behaviour was measured against Typesafe Config 1.4.9 (Apache-2.0, the library Pekko uses) with the oracle; none of its code was copied.
//! Where a value comes from (Q-CFG-15 (a)): its text is the description error messages and renders show.

use std::fmt;

/// The origin of a value. The file of an application configuration is not tracked (AC-CFG-001).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Origin {
    /// 1-based lines of the parsed text.
    Text { first: u32, last: u32 },
    /// The value of an environment variable.
    Env,
    /// What joining origins of different kinds gives, already described.
    Merged(String),
}

impl Origin {
    pub(crate) fn line(line: u32) -> Origin {
        Origin::Text {
            first: line,
            last: line,
        }
    }

    /// The first text line (1 when there is none), for the messages that only name a line.
    pub(crate) fn first_line(&self) -> u32 {
        match self {
            Origin::Text { first, .. } => *first,
            Origin::Env | Origin::Merged(_) => 1,
        }
    }

    /// The origin of two pieces joined: text origins span their lines; otherwise two different descriptions are listed
    /// after `merge of ` (the prefix of a part is not repeated), and the same description twice stays, without it.
    fn merge(&self, other: &Origin) -> Origin {
        match (self, other) {
            (Origin::Env, Origin::Env) => Origin::Env,
            (
                Origin::Text { first, last },
                Origin::Text {
                    first: other_first,
                    last: other_last,
                },
            ) => Origin::Text {
                first: *first.min(other_first),
                last: *last.max(other_last),
            },
            _ => {
                let bare = |origin: &Origin| {
                    let text = origin.to_string();
                    match text.strip_prefix("merge of ") {
                        Some(parts) => parts.to_owned(),
                        None => text,
                    }
                };
                let (left, right) = (bare(self), bare(other));
                Origin::Merged(if left == right {
                    left
                } else {
                    format!("merge of {left},{right}")
                })
            }
        }
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Origin::Text { first, last } if first == last => write!(f, "String: {first}"),
            Origin::Text { first, last } => write!(f, "String: {first}-{last}"),
            Origin::Env => f.write_str("env variables"),
            Origin::Merged(description) => f.write_str(description),
        }
    }
}

/// The origin of the string a concatenation gives: the text written between two substitutions is one piece (it was
/// joined when parsed), then the pieces are merged from left to right. A missing substitution still separates.
#[derive(Default)]
pub(crate) struct JoinedOrigin {
    merged: Option<Origin>,
    written: Option<Origin>,
}

impl JoinedOrigin {
    fn merge_into(into: &mut Option<Origin>, origin: &Origin) {
        *into = Some(match into.take() {
            Some(before) => before.merge(origin),
            None => origin.clone(),
        });
    }

    /// A piece written in the document.
    pub(crate) fn written(&mut self, origin: &Origin) {
        JoinedOrigin::merge_into(&mut self.written, origin);
    }

    /// A substitution, with the origin of its value when it has one.
    pub(crate) fn substituted(&mut self, origin: Option<&Origin>) {
        if let Some(text) = self.written.take() {
            JoinedOrigin::merge_into(&mut self.merged, &text);
        }
        if let Some(origin) = origin {
            JoinedOrigin::merge_into(&mut self.merged, origin);
        }
    }

    pub(crate) fn finish(mut self) -> Option<Origin> {
        self.substituted(None);
        self.merged
    }
}
