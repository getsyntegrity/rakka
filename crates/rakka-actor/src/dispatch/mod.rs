//! Dispatch: the thread-pool dispatcher and the internal system messages.

pub mod bounded_node_queue;
pub(crate) mod configured;
pub(crate) mod dead_letter_mailbox;
#[cfg(test)]
mod default_mailbox_tests;
pub mod deque_mailbox;
pub(crate) mod dispatcher;
pub(crate) mod dispatchers;
#[cfg(test)]
mod envelope_identity_tests;
#[cfg(test)]
mod executor_generation_tests;
#[cfg(test)]
mod executor_rejection_tests;
pub(crate) mod mailbox_close;
#[doc(hidden)]
pub mod mailbox_status;
pub(crate) mod mailbox_view;
pub mod mailboxes;
pub mod message_queue;
pub mod queue_semantics;
pub mod single_consumer_mailbox;
pub(crate) mod sysmsg;
#[doc(hidden)]
pub mod system_queue;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod thread_pool_tests;
pub(crate) mod turn;
#[doc(hidden)]
pub use sysmsg::Failed;
pub use sysmsg::Terminated;
