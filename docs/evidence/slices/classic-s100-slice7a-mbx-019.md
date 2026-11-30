# AC-MBX-019: `numberOfMessages` may be approximate

The count clauses (the row stays `partial` until the view of Q-RT-4 exists). No production behaviour changed (one
doc comment): the tests and recorded cases characterize behaviour that already existed, and no RED is claimed.

Pekko paths are under `actor/src/main/scala/org/apache/pekko/dispatch/` of 2.0.0. Rust paths are under
`crates/rakka-actor/`.

## Traceability

| Clause | Pekko | Code | Tests and recorded cases |
|---|---|---|---|
| The count may be an estimate; a queue that cannot count may answer 0 | `Mailbox.scala:109-115,388-393` | `src/dispatch/message_queue.rs` `MessageQueue::number_of_messages` (documented) | `mb-0048` (MBX-NM-02): a queue that always answers 0 is accepted |
| Presence is asked with `hasMessages`, never read from the count | `Mailbox.scala:111-115,248-260` | no production code calls `number_of_messages` (its only calls outside tests are delegations); the cell schedules with `has_messages` | `mb-0048`: throughput 1, count 0, the three queued messages are all processed (integration, real system) |
| The built-in queues' count | `Mailbox.scala:418-420,452-454,540-541` | each queue's `number_of_messages` | `mb-0047` (MBX-NM-01) |
| A1: the count is -1 or exact, and `hasMessages == (expected != 0)` | `actor-tests/.../dispatch/MailboxConfigSpec.scala:99-105` | the four queues answer exactly | `every_built_in_queue_counts_what_it_holds_and_says_whether_it_has_messages`, `mb-0047` |

`-1` cannot be expressed by the Rust `usize`. It is only a tolerance of the spec's helper for a queue that does not count;
no 2.0.0 queue ported here answers it, and the documented answer of such a queue is 0.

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
