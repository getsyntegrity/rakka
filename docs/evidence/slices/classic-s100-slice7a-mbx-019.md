# AC-MBX-019: `numberOfMessages` may be approximate

Closure under Q-X-25 and Q-RT-4. The first independent review asked for the view that Q-RT-4 assigns to this row; the new
review passed. The count clauses are characterization of behaviour that already existed (no RED claimed); the view is
new and was written test first.

Pekko paths are under `actor/src/main/scala/org/apache/pekko/dispatch/` of 2.0.0. Rust paths are under
`crates/rakka-actor/`.

## Traceability

| Clause | Pekko | Code | Tests and recorded cases |
|---|---|---|---|
| The count may be an estimate; a queue that cannot count may answer 0 | `Mailbox.scala:109-115,388-393` | `src/dispatch/message_queue.rs` `MessageQueue::number_of_messages` (documented) | `mb-0048` (MBX-NM-02): a queue that always answers 0 is accepted |
| Presence is asked with `hasMessages`, never read from the count | `Mailbox.scala:111-115,248-260` | no scheduling decision reads `number_of_messages` (outside tests it is called only by delegating queues and by the internal view, `src/actor/cell.rs` `view_mailbox`); the cell schedules with `has_messages` | `mb-0048`: throughput 1, count 0, the three queued messages are all processed (integration, real system) |
| The built-in queues' count | `Mailbox.scala:418-420,452-454,540-541` | each queue's `number_of_messages` | `mb-0047` (MBX-NM-01) |
| A1: the count is -1 or exact, and `hasMessages == (expected != 0)` | `actor-tests/.../dispatch/MailboxConfigSpec.scala:99-105` | the four queues answer exactly | `every_built_in_queue_counts_what_it_holds_and_says_whether_it_has_messages`, `mb-0047` |

`-1` cannot be expressed by the Rust `usize`. It is only a tolerance of the spec's helper for a queue that does not count;
no 2.0.0 queue ported here answers it, and the documented answer of such a queue is 0.

## The internal mailbox view (Q-RT-4)

Q-RT-4 (`docs/decisions/owner-decisions.tsv`, accepted 2026-11-18): "aceptar (a), como vista interna (no API pública
estable) en AC-MBX-019", where (a) is a read-only view with `is_scheduled`, `has_messages`, `number_of_messages`,
`is_suspended` and `current_message`. It is `pub(crate)`: `ActorRef::view_mailbox` and `dispatch/mailbox_view.rs`. The
tests are `src/actor/mailbox_view_tests.rs` (integration, real actors). `SM` is `routing/SmallestMailbox.scala`.

| Read | Pekko | Code | Tests |
|---|---|---|---|
| `has_messages`, `number_of_messages` of a started actor | `SM:122-125,148-151`; `actor/dungeon/Dispatch.scala:67-69` | `actor/cell.rs` `view_mailbox` | `a_busy_actor_shows_its_current_message_and_what_waits_behind_it`, `a_suspended_actor_keeps_its_messages_and_says_it_is_suspended` |
| The same before the real cell exists: the unstarted queue | `actor/RepointableActorRef.scala:309-317` | `actor/repointable.rs` `view_mailbox` | `a_child_that_has_not_started_shows_only_what_is_queued_for_it` |
| `is_scheduled`, `is_suspended`: only an actor cell answers them | `SM:104-114,133-140` | `ActorCellView`; `cell: None` for an unstarted reference | the four tests of a started actor and the unstarted one |
| `current_message`: set while a message is processed, forgotten after a successful one | `SM:109`; `actor/ActorCell.scala:572-578` | `ActorCellView::current_message` | `a_busy_actor_...`, `an_idle_actor_has_no_message_no_turn_and_no_current_message` |
| A stopped actor: nothing queued, not suspended | closed mailbox | the same | `a_stopped_actor_has_no_message_is_not_suspended_and_has_no_current_message` |
| A reference without a cell has no view | `SM:105,123,134,149` (`ActorRefWithCell`) | `InternalActorRef::view_mailbox` default | `a_reference_without_a_cell_has_no_view` |

What a router makes of these reads (processing = scheduled and a current message; an unstarted routee counts as suspended;
a reference without a cell counts as free) belongs to AC-RT-008 and is not ported. The view has no consumer yet, so it is
marked `allow(dead_code)` outside tests.

RED before the code (`cargo test -p rakka-actor --lib mailbox_view`):

```
error[E0432]: unresolved import `crate::dispatch::mailbox_view`
error[E0599]: no method named `view_mailbox` found for struct `actor_ref::ActorRef` in the current scope
```

GREEN: 6 passed.

Added after the review (low finding): `current_message` of an actor suspended after a failure (`actor/ActorCell.scala:572-578`),
`an_actor_suspended_after_a_failure_still_shows_the_message_that_failed`. **Characterization**: it passed on its first run
(`cargo test -p rakka-actor --lib mailbox_view_tests`, 7 passed).

## A limit of `mb-0048`

The `count` and `has` printed "while held" come from the harness, which reads its own wrapper over the queue the mailbox
type created (the Java case asks the actor's cell). The public API of the crate gives no way to ask the actor; what the
case shows about the runtime is that all queued messages are processed.

## Dependency AC-RT-008 (`pending`)

`SmallestMailbox` is the consumer of the count (`routing/SmallestMailbox.scala:82-84,148-149`). No clause of this row asks
for any part of it.

Queues Pekko has and Rakka does not (the blocking `BoundedMailbox`, control-aware and priority mailboxes) belong to their
own rows; this row states a permission about the count, not their existence.

## Commands

```
cargo test -p rakka-actor --lib -- message_queue::tests             # 12 passed
cargo test -p rakka-actor --test recorded_pekko recorded_mailbox    # 1 passed
```

Oracle: `mb-0047` and `mb-0048` recorded with `rust-anything app record` over `oracle/run.sh`.
