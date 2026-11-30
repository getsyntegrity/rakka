# AC-SCH-005: `Cancellable`

Closure under Q-X-25. Independent review: pending (to be done by the coordinator). It replaces the conclusion of
`sch-005-already-cancelled.md`, which left the row `partial` for the missing fixed rate; that is now
`classic-s100-slice7a-fixed-rate.md`.

Pekko paths are under `actor/src/main/scala/org/apache/pekko/actor/` of 2.0.0; LARS is `LightArrayRevolverScheduler.scala`;
specs are `actor-tests/src/test/scala/org/apache/pekko/actor/SchedulerSpec.scala`. Rust is
`crates/rakka-actor/src/actor/scheduler.rs`; unit tests are `scheduler_tests.rs`; integration tests with a real system are `crates/rakka-actor/tests/classic_scheduler.rs`.

## Traceability

| Clause | Pekko | Code | Tests and recorded cases |
|---|---|---|---|
| `cancel` is true only for the call that cancelled; the second is false; `isCancelled` is then true (A1 `:127-133`) | `Scheduler.scala:449-466`; LARS `:396-434` | `Cancellable::cancel`/`is_cancelled`; `timer_wheel.rs` `TimerTask` | `sc-0002`, `sc-0006`; `tests/classic_scheduler.rs::a_cancelled_message_is_never_sent_and_only_the_first_cancel_succeeds` |
| After the task ran, `cancel` and `isCancelled` are false (A2 `:146-154`) | LARS `:396-434` | the same | `sc-0001`; `tests/classic_scheduler.rs::a_message_arrives_once_never_early_with_the_given_sender_and_cannot_be_cancelled_afterwards` |
| `Cancellable.alreadyCancelled`: `cancel` false, `isCancelled` true | `Scheduler.scala:468-472` | `Cancellable::ALREADY_CANCELLED` | `sc-0014`; `the_already_cancelled_task_is_cancelled_and_cancelling_it_never_succeeds` |
| Periodic: `AtomicCancellable` cancels the current task and leaves null; first cancel true | `Scheduler.scala:497-533`; LARS `:134-170` | `Repetition::cancel`, shared by both paces | fixed delay `sc-0007`..`sc-0009`, `sc-0011`..`sc-0013`; fixed rate `sc-0015`..`sc-0019`; `a_cancel_during_the_send_prevents_the_next_one` |
| Cancelled during the initial delay: no execution (A3 `:316-330`), both adapters | | the same | `sc-0008`, `sc-0015`; `a_fixed_rate_repetition_cancelled_during_the_initial_delay_never_sends` |
| Cancelled after the initial delay: exactly one execution (A4 `:332-346`), both adapters | | the same | fixed delay `cancelling_a_repetition_stops_it_and_only_the_first_cancel_succeeds`; fixed rate `sc-0018`, `cancelling_a_fixed_rate_repetition_stops_it_and_only_the_first_cancel_succeeds` |

The specs schedule closures; here the executions are observed as messages. Pekko returns the same `TaskHolder`
(`Scheduler.scala:355-359`) and the same `AtomicCancellable` for both.

## Dependency AC-SCH-001 (`partial`)

| Pending part | Needed here? |
|---|---|
| `scheduleOnce` of a `Runnable` or closure | No: no clause depends on what the task is |
| `pekko.scheduler.*` settings | No |
| Negative delay and executor (Q-SCH-5, proposed; it lists AC-SCH-001 only) | No: no clause observes either |
| Timing assertions not ported 1:1 | No: no clause states a time |

## Other rows touched

- AC-SCH-003 (`pending` before): the message form of the fixed rate exists now; it stays `partial`.
- `SchedulerTask.cancelled()` (`:135-144,348-363`) is AC-SCH-006, not part of this row.

## Commands

```
cargo test -p rakka-actor --lib scheduler                        # 19 passed
cargo test -p rakka-actor --test classic_scheduler               # the two integration tests above
cargo test -p rakka-actor --test recorded_pekko recorded_scheduler  # 1 passed
```
