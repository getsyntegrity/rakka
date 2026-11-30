// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/routing/SmallestMailbox.scala, actor/dungeon/Dispatch.scala and actor/RepointableActorRef.scala (Apache-2.0).
//! The internal, read-only view of an actor's mailbox (`Q-RT-4`), for `SmallestMailbox` and the pool resizers. It is not a
//! public API. Every read is approximate: the actor keeps running while it is looked at.

// the consumers (AC-RT-008, AC-RT-013.2, AC-RT-014) are not ported yet: only the tests read the view
#![cfg_attr(not(test), allow(dead_code))]

use crate::actor::props::AnyMessage;

/// What the routers read from an `ActorRefWithCell` (`SmallestMailbox.scala:104-152`).
pub(crate) struct MailboxView {
    /// `underlying.hasMessages`: user messages wait.
    pub(crate) has_messages: bool,
    /// `underlying.numberOfMessages`: how many, as the queue counts them.
    pub(crate) number_of_messages: usize,
    /// `None` while the reference has no actor cell yet (`UnstartedCell`).
    pub(crate) cell: Option<ActorCellView>,
}

/// What only an `ActorCell` can answer.
pub(crate) struct ActorCellView {
    /// `mailbox.isScheduled`: a turn is scheduled or running.
    pub(crate) is_scheduled: bool,
    /// `mailbox.isSuspended`.
    pub(crate) is_suspended: bool,
    /// `currentMessage`: the message being processed, or the one that failed. It is not always a user message: after a
    /// child's failure was handled it stays that `Failed` envelope. `None` after a successful user message.
    pub(crate) current_message: Option<AnyMessage>,
}
