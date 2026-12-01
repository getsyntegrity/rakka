# `scheduleAtFixedRate` of a message (part of AC-SCH-003, needed by AC-SCH-005)

AC-SCH-005 asks for the cancellation of periodic tasks, and `SchedulerSpec` runs its cancellation tests over both adapters
(`actor-tests/src/test/scala/org/apache/pekko/actor/SchedulerSpec.scala:196-215,316-346`). This adds the message form of the
fixed rate. AC-SCH-003 stays `partial`.

Pekko: `actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:134-170,224-244`,
`Scheduler.scala:284-306,497-533`. Rust: `crates/rakka-actor/src/actor/scheduler.rs`.

## Behaviour and evidence

| Behaviour | Code | Tests and recorded cases |
|---|---|---|
| Interval of zero rejected; interval too far rejected; checked before the initial delay | `period_ticks` | `sc-0017` (SCH-FR-04) |
| First send after the initial delay (at once for zero), then one per interval counted from the first due time | `Pace::FixedRate` | `sc-0016`, `sc-0018`; `a_fixed_rate_message_is_sent_once_per_interval` |
| Late sends are made up for: the next wait is `max(interval - drift, 1 ns)`, not rounded up | `Pace::ticks_to_next_send` | `a_fixed_rate_makes_up_for_the_sends_missed_while_the_timer_overslept` (`SCH-MC-01`) |
| Ends when the target is terminated after a send, not cancelled | `deliver` | `sc-0019` |
| Cancellation | `Repetition::cancel` | `sc-0015`, `sc-0018`; the two `cancelling`/`cancelled` tests of the fixed rate |

The made-up sends are compared with a Pekko run on a controlled clock (below); the measured rates of `SchedulerSpec.scala:420-449` (timing) are not ported.

## RED (before the production code)

`cargo test -p rakka-actor --lib scheduler` and `--test recorded_pekko recorded_scheduler`:

```
error[E0599]: no method named `schedule_at_fixed_rate` found for struct `Scheduler` in the current scope
error[E0599]: no method named `schedule_at_fixed_rate` found for reference `&Scheduler` in the current scope
```

## GREEN

The same commands: 19 passed; 1 passed.

## Catch-up burst: oracle case with a manual clock (review finding)

`SCH-MC-01` runs Pekko 2.0.0's `LightArrayRevolverScheduler` on a manual clock with the executions on the timer thread, as
`SchedulerSpec.withScheduler` does (`SchedulerSpec.scala:795-862`), and prints the sends of each wake-up
(`cases/oracle-only/scheduler.golden`):

```
fixed rate [0, 0, 0, 1, 5, 1, 0, 1, 0, 1, 0] | fixed delay [0, 0, 0, 1, 1, 0, 1, 0, 1, 0, 1]
```

The first port sent one missed message per turn of the timer instead. RED, with the unit test comparing with that line:

```
  left: "fixed rate [0, 0, 0, 1, 2, 1, 1, 1, 1, 1, 1] | ..."
 right: "fixed rate [0, 0, 0, 1, 5, 1, 0, 1, 0, 1, 0] | ..."
```

The timer thread now drains its queue until it is empty, as `checkQueue` does
(`LightArrayRevolverScheduler.scala:285-305`), so what an execution adds is seen in the same pass. GREEN: 19 passed. With a
real dispatcher the executions run on other threads, as in Pekko, and how many sends one pass makes depends on timing.

## API

New public method `Scheduler::schedule_at_fixed_rate`, additive. It has the shape of `schedule_once` and
`schedule_with_fixed_delay` (no executor, a delay that cannot be negative). Q-SCH-5 (still proposed) now names it and
AC-SCH-003;
Pekko rejects a negative interval with `IllegalArgumentException` as it does zero, and here it cannot be expressed.

## Pending of AC-SCH-003

Tasks that are not messages (`Runnable`, closures, `SchedulerTask`), the measured rates, and the negative interval above.

Mutant registered after the review: `fixed-rate-takes-the-queue-only-once` (unit test of `SCH-MC-01`), not run (Q-X-23).
