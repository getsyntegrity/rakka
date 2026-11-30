// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/PekkoException.scala (Apache-2.0).
//! `PekkoException` and `ConfigurationException`.
//!
//! Two separate types: Pekko's `ConfigurationException extends PekkoException`
//! has no counterpart in the type system (Q-UTIL-4), and `OnlyCauseStackTrace`
//! is not ported because Rust errors carry no stack trace.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

type Cause = Arc<dyn Error + Send + Sync>;

/// Takes the cause out of an exception of this module.
fn take_cause(error: &mut (dyn Error + Send + Sync + 'static)) -> Option<Cause> {
    if let Some(exception) = error.downcast_mut::<PekkoException>() {
        return exception.cause.take();
    }
    error.downcast_mut::<ConfigurationException>()?.cause.take()
}

/// Drops a chain of causes one link at a time. Dropping each from inside the one before it takes a stack frame per link,
/// and a long chain would abort the process.
fn drop_chain(mut next: Option<Cause>) {
    while let Some(mut cause) = next {
        // a cause another holder shares stays whole: its last holder drops it, through here again
        next = Arc::get_mut(&mut cause).and_then(take_cause);
    }
}

/// The class, message and cause of an exception of this module.
type Parts<'a> = (
    &'static str,
    &'a str,
    Option<&'a (dyn Error + Send + Sync + 'static)>,
);

fn parts<'a>(error: &'a (dyn Error + Send + Sync + 'static)) -> Option<Parts<'a>> {
    if let Some(e) = error.downcast_ref::<PekkoException>() {
        return Some((e.java_class(), e.message(), e.cause()));
    }
    let e = error.downcast_ref::<ConfigurationException>()?;
    Some((e.java_class(), e.message(), e.cause()))
}

/// What a derived `Debug` writes for the chain (on one line), walked in a loop.
fn write_chain(f: &mut fmt::Formatter<'_>, (class, message, cause): Parts<'_>) -> fmt::Result {
    write!(f, "{class} {{ message: {message:?}, cause: ")?;
    let mut nested = 0usize;
    let mut next = cause;
    while let Some(error) = next {
        let Some((class, message, deeper)) = parts(error) else {
            write!(f, "Some({error:?})")?;
            break;
        };
        write!(f, "Some({class} {{ message: {message:?}, cause: ")?;
        nested += 1;
        next = deeper;
    }
    if next.is_none() {
        f.write_str("None")?;
    }
    f.write_str(" }")?;
    (0..nested).try_for_each(|_| f.write_str(") }"))
}

macro_rules! pekko_exception {
    ($(#[$doc:meta])* $name:ident, $class:literal) => {
        $(#[$doc])*
        ///
        /// The cause is shared, so a clone sees the same cause the way every
        /// holder of one Java exception instance does.
        #[derive(Clone)]
        pub struct $name {
            message: String,
            cause: Option<Arc<dyn Error + Send + Sync>>,
        }

        impl $name {
            /// The Java constructor taking only a message.
            pub fn new(message: impl Into<String>) -> Self {
                Self { message: message.into(), cause: None }
            }

            /// The Java constructor taking a message and a cause.
            pub fn with_cause(
                message: impl Into<String>,
                cause: impl Error + Send + Sync + 'static,
            ) -> Self {
                Self { message: message.into(), cause: Some(Arc::new(cause)) }
            }

            /// `getMessage`.
            pub fn message(&self) -> &str {
                &self.message
            }

            /// `getCause`.
            pub fn cause(&self) -> Option<&(dyn Error + Send + Sync + 'static)> {
                self.cause.as_deref()
            }

            /// Simple name of the Java class.
            pub fn java_class(&self) -> &'static str {
                $class
            }
        }

        impl Drop for $name {
            fn drop(&mut self) {
                drop_chain(self.cause.take());
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write_chain(f, (self.java_class(), self.message(), self.cause()))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.message)
            }
        }

        impl Error for $name {
            fn source(&self) -> Option<&(dyn Error + 'static)> {
                self.cause().map(|c| c as &(dyn Error + 'static))
            }
        }
    };
}

pekko_exception!(
    /// `PekkoException`: the base error of the library.
    PekkoException,
    "PekkoException"
);
pekko_exception!(
    /// `ConfigurationException`: Pekko detected a problem with the provided configuration.
    ConfigurationException,
    "ConfigurationException"
);

#[cfg(test)]
mod tests {
    use super::*;

    /// Far more than a stack of a test thread holds frames for.
    const LINKS: usize = 200_000;

    fn root() -> std::io::Error {
        std::io::Error::other("root")
    }

    /// `LINKS` exceptions, one the cause of the next, the two types alternating.
    fn deep_chain() -> PekkoException {
        let mut chain = PekkoException::with_cause("link", root());
        for link in 1..LINKS {
            chain = if link % 2 == 0 {
                PekkoException::with_cause("link", chain)
            } else {
                PekkoException::with_cause(
                    "link",
                    ConfigurationException::with_cause("link", chain),
                )
            };
        }
        chain
    }

    fn causes(error: &(dyn Error + 'static)) -> usize {
        let mut count = 0;
        let mut next = error.source();
        while let Some(cause) = next {
            count += 1;
            next = cause.source();
        }
        count
    }

    #[test]
    fn a_very_long_cause_chain_is_dropped_one_link_at_a_time() {
        let chain = deep_chain();
        assert!(causes(&chain) >= LINKS);
        drop(chain);
    }

    #[test]
    fn a_very_long_cause_chain_is_formatted_without_recursion() {
        let text = format!("{:?}", deep_chain());
        assert!(text.starts_with("PekkoException { message: \"link\", cause: Some("));
        assert!(text.contains("message: \"link\", cause: Some(Custom {"));
        assert!(text.ends_with(") }) }) }"));
    }

    #[test]
    fn a_cause_shared_with_another_holder_keeps_its_whole_chain() {
        let chain = deep_chain();
        let kept = chain.clone();
        let links = causes(&kept);
        drop(chain);
        assert_eq!(causes(&kept), links);
    }

    #[test]
    fn debug_names_each_exception_with_its_message_and_cause() {
        let alone = ConfigurationException::new("bad");
        assert_eq!(
            format!("{alone:?}"),
            "ConfigurationException { message: \"bad\", cause: None }"
        );
        let nested = PekkoException::with_cause("boom", alone);
        assert_eq!(
            format!("{nested:?}"),
            "PekkoException { message: \"boom\", cause: Some(ConfigurationException { message: \"bad\", cause: None }) }"
        );
    }
}
