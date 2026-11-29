# AC-SUP-006.1: OneForOneStrategy, the failed child only and `maxNrOfRetries` without a window

Closure under Q-X-25, extended to `pending` dependencies by Q-X-27. Independent review (2026-11-29): passes on substance;
its findings are applied here. Source paths are under `actor/src/main/scala/org/apache/pekko/` of Pekko 2.0.0,
spec paths under `actor-tests/src/test/scala/org/apache/pekko/actor/`.

## Traceability

| Clause | Pekko | Rakka | Unit | Integration, recorded cases |
|---|---|---|---|---|
| The directive applies to the failed child only | `actor/FaultHandling.scala:667-678` | `cell.rs` `process_failure` (one child unless all-for-one) | `each_child_has_its_own_counter` | `the_healthy_sibling_is_not_affected_by_any_directive`, `the_limit_is_counted_per_child` (`classic_supervision.rs`); `l06-counter-per-child` |
| Limit < 0: unlimited | `FaultHandling.scala:305-306` (`maxNrOfRetriesOption`), `:61` | `supervision.rs` `request_restart_permission` | `a_negative_limit_is_unlimited` | `l07-unlimited-minus-one`, `l08-negative-is-unlimited`; A4, A5 ports |
| Limit 0: no restart, the first failure stops | `:58` | same | `zero_retries_refuse_the_first_restart` | `l01-max-zero-first-stops`; A1 port |
| Limit N: N restarts, the next failure stops (`count += 1 <= N`) | `:59` | same | `the_last_allowed_restart_is_granted_and_the_first_beyond_it_is_refused` | `l02`..`l04`; A2, A3, A6 ports |
| `count` is a JVM `Int` | `:49`, `:59` | `wrapping_add` | `the_count_of_the_largest_limit_wraps_as_a_jvm_int` | not observable in a scenario (2^31 restarts) |
| Refused: `context.stop(child)` | `:677` | `process_failure` -> `stop_actor` | - | `l01` (watcher sees `Terminated`); ports A1, A3, A6 |
| `restartChild(suspendFirst = false)` | `:447-451`, `:675` | `process_failure` sends no `Suspend` to the failed child | - | every restart port and `l02`..`l04` answer after the restart (a second suspension would hold the messages) |
| Resume and Stop do not consume the limit | `:674` (`restart &&`) | `restart && {..}` | - | `l05-resume-does-not-count`, `resume_and_stop_directives_do_not_consume_the_limit` |

## Spec assertions

| A | Spec | Test | Kind |
|---|---|---|---|
| A1 | `SupervisorSpec.scala:234-239` | `not_restart_child_more_times_than_permitted` | port, characterisation |
| A2 | `SupervisorSpec.scala:242-292` | `restart_properly_when_same_instance_is_returned` (`classic_lifecycle_specs.rs`) | existing |
| A3 | `RestartStrategySpec.scala:172-220` | `employee_is_not_restarted_after_max_retries` | port, characterisation |
| A4 | `RestartStrategySpec.scala:91-112` | `employee_is_immortal_without_max_restarts` | port, characterisation |
| A5 | `SupervisorSpec.scala:574-587` | `restarts_a_child_infinitely_with_minus_one` | port, characterisation |
| A6 | `SupervisorSpec.scala:603-614` | `an_infinite_window_still_respects_the_retries` | port, characterisation |

New ports are in `crates/rakka-actor/tests/classic_restart_limit_specs.rs` (`ask` replaced by `tell` plus a channel). Their `Employee` overrides `pre_restart` as a no-op while the spec actors
keep the default one. A2's second assertion (`restarts + 1` logged errors) belongs to AC-SUP-003 and is not asserted here.

## RED / GREEN (the only production change)

RED, `cargo test -p rakka-actor --lib the_count_of_the_largest_limit` before the change:

```
panicked at crates/rakka-actor/src/actor/supervision.rs:261:9:
attempt to add with overflow
test result: FAILED. 0 passed; 1 failed
```

GREEN after `self.count = self.count.wrapping_add(1)`: `cargo test -p rakka-actor --lib actor::supervision::tests`,
11 passed; `cargo test -p rakka-actor --test classic_restart_limit_specs`, 5 passed. The five spec ports describe behaviour that
already existed: no RED is claimed for them.

## Dependencies and open questions

- AC-SUP-003 (`pending`): logging of the failures and the log levels of the directives. No clause of this row needs it: the row
  is about which child the directive applies to and whether the restart is granted.
- Q-SUP-2 (`proposed`) lists this row; its subject is the arithmetic of `withinTimeRange`, which is AC-SUP-006.2, and its own
  text says AC-SUP-006.1 can advance. No window exists in Rakka's `OneForOneStrategy`, and this row's contract is "without a
  window". The reviewer should confirm this reading.
- The contract's condition "`(None, _)` -> true" holds only without a window (`FaultHandling.scala:60`: `(x, Some(window))` is
  matched first); the window case is AC-SUP-006.2.

Mutant registered, not run (Q-X-23): `restart-count-fails-at-the-largest-limit`.
