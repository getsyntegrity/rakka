# AC-SUP-001: failure propagation (suspend the actor and its children, report `Failed` to the parent)

Closure under Q-X-25 and Q-X-27. Independent review: pending (to be done by the coordinator). No production code changed.
Source paths are under `actor/src/main/scala/org/apache/pekko/actor/` of Pekko 2.0.0.

## Traceability

| Clause | Pekko | Rakka (`actor/cell.rs`) | Tests and recorded cases |
|---|---|---|---|
| A non-fatal exception in `invoke` or `systemInvoke` goes to `handleInvokeFailure` | `ActorCell.scala:527-544,579-581` | `handle_invoke_failure`, `fail` | `s01`..`s06`; `fp-suspend-send-fails`, `fp-resume-send-fails` |
| The actor suspends its mailbox; no user message is processed | `dungeon/FaultHandling.scala:218` | `suspend_and_report` (`status.suspend`) | `suspend_children_while_failing` (A1), `r05-mailbox-kept-in-order`, `a06-restart-next-queued` |
| Marked failed: by the child whose `Failed` is current, else by itself | `:220-224` | `suspend_and_report`, `current_failed_child` | `classic_fault_propagation.rs` (`a_system_message_that_throws_after_a_failed_child_does_not_suspend_that_child_again`, `a_failed_that_an_actor_sent_to_itself_does_not_spare_the_child_it_names`); `fp-system-message-failure-keeps-the-perpetrator`, `fp-forwarded-failed-has-no-perpetrator` |
| No `isFailed` guard: an already failed actor suspends and reports again, the perpetrator unchanged | `:215-234` | `suspend_and_report` | `refailure_tests.rs` (3 tests) |
| Every child is suspended except that child and `childrenNotToSuspend` | `:225`, `finishRecreate` `:292-297` | `suspend_and_report` (filter) | `s01`, `s05`; `classic_restart_survivors.rs::a_restart_after_a_failed_post_restart_skips_pre_restart_and_keeps_the_survivor_working` |
| `Failed(self, cause, uid)` to the parent; the uid is the one in the reference | `:226-233` | `SystemMessage::Failed { child: self_ref, cause }` | `classic_escalate.rs`, `s02`, `a13-sequence-all-three` |
| `InterruptedException` is wrapped in `ActorInterruptedException` | `:227-229` | `Throwable::reported_to_supervisor` | `classic_interrupted_exception.rs`; `ie-receive-restart`, `ie-decider` |
| The handling itself fails: emergency stop | `:235-244` | `emergency_stop` | `classic_emergency_stop.rs`; `es-handling-fails`, `es-only-child-gone` |

## Spec assertions

| A | Spec | Test | Kind |
|---|---|---|---|
| A1 | `SupervisorHierarchySpec.scala:832-859` | `suspension_spec_tests.rs::suspend_children_while_failing` | existing port |
| A2 | `SupervisorSpec.scala:389-399` | `messages_sent_around_a_failure_are_processed_in_the_order_sent` | port, characterisation |
| A3 | `SupervisorSpec.scala:313-318` | `a_restarted_actor_answers_the_call_that_follows_its_kill` | port, characterisation |

A2 and A3 are in `tests/classic_supervision_specs.rs`. The behaviour already existed: no RED is claimed.

## Dependencies and open points

- AC-CELL-013.1 (`partial`): its missing items are Q-CELL-14 (an `InterruptedException` thrown by the user queue's `dequeue`
  or `hasMessages`) and its own A1. Neither is a clause of this row.
- AC-SUP-016 (`partial`): the contract of this row only requires that a failing handling stops the actor in emergency, which
  is implemented and recorded. What AC-SUP-016 lacks (stack trace text, nested `finally`, unconfirmed paths) is its own.
- Q-SUP-6 (accepted with changes): Rakka also supervises a `Throwable` declared with a class `NonFatal` does not match.
  Registered divergence of this row. Q-MBX-17 (proposed) is about failures of the user queue and lists AC-CELL-030 and
  AC-MBX-002, not this row.
- Q-SUP-15 (accepted with changes): parity kept; the permanent suspension of an unreached child is a recorded risk.
- The earlier note "without an instance `handleFailure` uses the default strategy" is about the parent deciding on a `Failed`
  (`handleFailure`, `:305-325`), which is AC-SUP-002, not `handleInvokeFailure`. It is moved to that row's notes and is still
  undecided there. The reviewer should confirm this reading.
- Read but not confirmed, same shape in Pekko's source (`:180-212`): a send that throws while a parent waits for a child. No
  clause of this row.

No mutant is added: no production code changed. Pending mutants of earlier slices stay registered.
