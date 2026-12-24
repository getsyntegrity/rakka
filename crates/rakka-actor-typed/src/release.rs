// Derived from Apache Pekko 2.0.0 actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala (Apache-2.0).
//! Releases what behaviors own one after the other, so that the depth of the ownership does not reach the stack.
//! It has no counterpart in Pekko, where the collector frees a behavior: the header names the type it releases.
//!
//! What a `Drop` of the user sees when it runs inside a release: a behavior it drops is released after it returns,
//! and so is a panic of that release. A `Drop` that waits there for those captures to be released waits forever.
//! Rust does not specify the order in which a closure drops its own captures.

use std::any::Any;
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;

/// What a behavior owns, once nobody needs to call it any more.
pub(crate) trait Captures: Send + Sync {}

impl<T: Send + Sync + ?Sized> Captures for T {}

type Queue = Vec<Arc<dyn Captures>>;

thread_local! {
    /// What waits for the release that is running in this thread; `None` when none is running.
    /// `ManuallyDrop`, so that it has no destructor and stays usable while the thread ends. It is `None` by then.
    static WAITING: ManuallyDrop<RefCell<Option<Queue>>> =
        const { ManuallyDrop::new(RefCell::new(None)) };
}

/// Drops `captures`: now if no release is running in this thread, else after the one that is. When the outermost call
/// returns, everything is released. A panic of a user's `Drop` does not stop the rest; the first one goes on at the end,
/// unless this thread is already unwinding, when it is swallowed.
pub(crate) fn release(captures: Arc<dyn Captures>) {
    WAITING.with(|waiting| {
        if let Some(queue) = waiting.borrow_mut().as_mut() {
            queue.push(captures);
            return;
        }
        *waiting.borrow_mut() = Some(Vec::new());
        let mut first_panic = None;
        let mut next = Some(captures);
        while let Some(captures) = next {
            let waited = waiting.borrow().as_ref().map_or(0, Vec::len);
            // AssertUnwindSafe: nothing is borrowed here, and what panicked is gone
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| drop(captures))) {
                match first_panic {
                    None => first_panic = Some(payload),
                    Some(_) => discard(payload),
                }
            }
            next = waiting.borrow_mut().as_mut().and_then(|queue| {
                // the last one is the next: what was just added goes in the order in which it was dropped
                queue[waited..].reverse();
                queue.pop()
            });
        }
        *waiting.borrow_mut() = None;
        if let Some(payload) = first_panic {
            if std::thread::panicking() {
                discard(payload);
            } else {
                resume_unwind(payload);
            }
        }
    });
}

/// A panic payload is a value of the user too: its `Drop` can panic. That second payload is never dropped, so the chain
/// ends here; it leaks what it owns.
fn discard(payload: Box<dyn Any + Send>) {
    if let Err(again) = catch_unwind(AssertUnwindSafe(|| drop(payload))) {
        std::mem::forget(again);
    }
}
