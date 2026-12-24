// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! A message that several holders read. Pekko hands a behavior a reference to the message, which the JVM keeps
//! alive for whoever holds it; this handle does the same without asking `M: Clone` (decision Q-T-BEH-7).
//! The type has no counterpart in Pekko: the header names the path that hands out the message.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

/// A shared, read-only message. A clone is another handle to the same message.
pub struct Shared<M>(Arc<M>);

impl<M> Shared<M> {
    pub fn new(message: M) -> Self {
        Self(Arc::new(message))
    }
}

impl<M> Clone for Shared<M> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<M> Deref for Shared<M> {
    type Target = M;

    fn deref(&self) -> &M {
        &self.0
    }
}

impl<M: fmt::Debug> fmt::Debug for Shared<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_shares_the_message_without_cloning_it() {
        struct NotClone {
            value: u8,
        }
        let first = Shared::new(NotClone { value: 7 });
        let second = first.clone();
        assert!(std::ptr::eq(&*first, &*second));
        assert_eq!(second.value, 7);
    }

    #[test]
    fn a_thread_safe_message_can_cross_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Shared<u8>>();
    }

    #[test]
    fn debug_shows_the_message() {
        assert_eq!(format!("{:?}", Shared::new(7)), "7");
    }
}
