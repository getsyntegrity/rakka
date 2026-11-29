# AC-MBX-005: `UnboundedMailbox`, the default mailbox

Closure under Q-X-25. Independent review: pending (to be done by the coordinator). No production behaviour changed: every
test and recorded case below is a characterization of behaviour that already existed, and no RED is claimed.

Pekko paths are under `actor/src/main/scala/org/apache/pekko/dispatch/` of 2.0.0; specs under
`actor-tests/src/test/scala/org/apache/pekko/`. Rust paths are under `crates/rakka-actor/src/`.

## Traceability

| Clause | Pekko | Code | Tests and recorded cases |
|---|---|---|---|
| FIFO; enqueue never refuses and never blocks for capacity; dequeue of an empty queue answers nothing | `Mailbox.scala:575-578,691-695` | `dispatch/message_queue.rs` `UnboundedMessageQueue` | `mb-0009`, `mb-0010` (MBX-MQ-01, MQ-02), `mb-0045` (MQ-04) |
| With several producers each one's messages keep their order (the order of arrival) | `Mailbox.scala:575-578,691-695` | `UnboundedMessageQueue` | `concurrent_producers_lose_nothing_and_keep_each_producers_order` |
| The count is the size of the queue; `hasMessages` is its non-emptiness | `Mailbox.scala:540-541` | `number_of_messages`, `has_messages` | `the_unbounded_count_is_consistent_with_the_queue_size_over_a_hundred_messages`, `mb-0045` |
| `cleanUp` moves everything to dead letters in order | `Mailbox.scala:542-550` | `clean_up` | `mb-0011` (MQ-03) |
| Semantics: unbounded, multiple consumers, not bounded | `Mailbox.scala:557-562,691` | `satisfies`, `produced_queue` | `mb-0045`; `the_unbounded_mailbox_promises_an_unbounded_queue_and_a_type_without_promise_a_plain_one` |
| It is the default mailbox | `reference.conf:678-682` | `mailboxes.rs` `lookup`; `props.rs` `new_message_queue` | A4 below |

## Spec assertions

| A | Spec | Test |
|---|---|---|
| A1 initial state: count 0, no messages | `dispatch/MailboxConfigSpec.scala:42-46,127-140` | `a_new_queue_is_empty` |
| A2 100 enqueues counted one by one, dequeued in order, then nothing | `:48-50,107-125` | `the_unbounded_count_is_consistent_with_the_queue_size_over_a_hundred_messages`, `mb-0045` |
| A3 10000 messages, 20 producers, 4 consumers: each consumed exactly once | `:77-79,142-192` | `several_consumers_take_every_message_of_several_producers_exactly_once`, `mb-0046` |
| A4 an actor without selection gets the unbounded queue | `actor/ActorMailboxSpec.scala:255-257` | `dispatch/default_mailbox_tests.rs::an_actor_without_mailbox_selection_gets_the_unbounded_queue` (integration, real system) |

## Corrections to the analysis

- `remainingCapacity == Int.MaxValue` was listed as part of A1. `UnboundedMailbox.MessageQueue extends ConcurrentLinkedQueue`
  (`Mailbox.scala:691`), so the `case aQueue: BlockingQueue[?]` branch of `ensureInitialMailboxState` never runs for it and
  the queue has no such method. Oracle case `MBX-MQ-06` printed by Pekko 2.0.0:
  `blockingQueue=false remainingCapacity=false`. It is in `cases/oracle-only/mailbox.golden` and listed as not produced by Rust (`PENDING`): it is a JVM class
  property. Nothing observable is dropped. The reviewer should confirm that this is a correction and not a relaxed criterion.
- A3 said "4 producers (step 500)". The spec makes one producer for every 500 of the 10000 messages, that is 20.

## Dependency AC-MBX-004 (`pending`)

| Pending part of AC-MBX-004 | Needed here? |
|---|---|
| `MessageQueue` and `MailboxType` | Yes, and present (`message_queue.rs`) |
| `MailboxType` instantiated by class name from `(Settings, Config)`, and its error texts | No: no clause of this row configures a type |
| Custom mailbox of a dispatcher (its A1) | No |

## Commands

```
cargo test -p rakka-actor --lib -- default_mailbox message_queue::tests   # 12 passed
cargo test -p rakka-actor --test recorded_pekko recorded_mailbox          # 1 passed
```

Oracle: `mb-0045` and `mb-0046` recorded with `rust-anything app record` over `oracle/run.sh`.
