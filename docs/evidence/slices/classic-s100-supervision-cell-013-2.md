# AC-CELL-013.2: stash of system messages by cell state

Closure under Q-X-25. Independent review (2026-11-29): asked for the missing `Resume`-while-waiting check, added here. No
production change: every clause already behaved so. The new tests are characterisation tests (no RED is claimed). Paths are under
`actor/src/main/scala/org/apache/pekko/` of Pekko 2.0.0; Rakka paths under `crates/rakka-actor/`.

The contract calls this state internal ("Oráculo: no aplica"), so the table, the state and the replay order are checked in the
crate against the source; what is observable between actors is also recorded from Pekko.

## Traceability

| Clause | Pekko | Rakka | Test | Recorded cases |
|---|---|---|---|---|
| State: waiting for the children of `Recreation` or `Creation`; else suspended mailbox; else default | `actor/ActorCell.scala:501-504`, `actor/dungeon/Children.scala:203-206` | `cell.rs` `delivery_state`, `waits_for_children` | `the_state_is_waiting_only_for_a_recreation_or_a_creation` | `cc-fail-restart`, `cc-fail-resume` (creation made again) |
| Default defers nothing; suspended defers `Failed`; waiting defers `Failed`, `Recreate`, `Suspend`, `Resume` | `actor/ActorCell.scala:515-520`, `dispatch/sysmsg/SystemMessage.scala:215-278` | `dispatch/sysmsg.rs` `is_deferred_in` | `a_suspended_cell_defers_only_failed_..` (all ten messages in the three states) | `sf-failed-until-resumed`, `sf-suspended-with-parent`, `sf-decided-after-restart`, `rc-dying-child-fails`, `rc-resume-mid-restart`, `sv-mid-restart` |
| `DeathWatchNotification`, `Create`, `Terminate`, `Supervise`, `Watch`, `Unwatch` are never deferred | `SystemMessage.scala:224-280` (no stash trait) | same | same table | `rc-watch-mid-restart`, `rc-supervise-mid-restart`; `MBX-UT-07` |
| Deferred messages are kept and taken back when the state goes down | `ActorCell.scala:465-474`, `:529`, `:546-548` | `process_all_system_messages` | `a_failure_deferred_while_waiting_stays_deferred_while_the_cell_is_still_suspended` (waiting -> suspended: a `Failed` stays deferred; suspended -> default: handled); `a_resume_deferred_while_waiting_runs_when_the_restart_ends_still_suspended` (waiting -> suspended: what only waiting defers is taken back) | `sf-*` |
| Taken back before the rest of the batch, in arrival order | `ActorCell.scala:548` (`rest.reversePrepend(unstashAll())`) | `todo.push_front` in reverse | `deferred_failures_run_in_arrival_order_before_the_rest_of_the_batch` (RED not applicable) | not observable in a scenario: needs one drained batch holding the death and a later message |
| `Terminate` while waiting is not deferred: the actor goes to `Termination` | `ActorCell.scala:538`, `dungeon/FaultHandling.scala` `terminate` | `terminate` / `set_termination_reason` | table (never deferred); `classic_stop_during_restart.rs` | `rc-watch-mid-restart` |
| A terminated cell discards what it deferred | `ActorCell.scala:741-742` (`clearFieldsForTermination`), `:550` | `finish_terminate` | `a_stopped_parent_never_decides_about_the_deferred_failure` | `sf-dropped-on-stop` |

## Spec assertions

| A | Source | Test |
|---|---|---|
| A1 | `SupervisorHierarchySpec.scala:861-912` | `a_creation_that_fails_five_times_ends_in_one_instance` (`tests/classic_supervision_specs.rs`); `rc-create-five-times` |
| A2 (state table, no spec) | source above | the two table tests |

## Test boundary

`src/actor/deferred_system_message_tests.rs` creates a real system and cells but substitutes the executor (`RunsOnDemand`, so one
turn drains a chosen batch) and sends `Failed` itself instead of letting children fail. By `docs/testing-policy.md` §1 these are
integration tests (real system); they deviate from §4 by living under `src/`. The integration with real failing children is `tests/classic_deferred_failure.rs` and the `sf-*` cases.
The three tests that existed before the review added the `Resume` one
(`deferred_failures_run_in_arrival_order_before_the_rest_of_the_batch`,
`a_failure_deferred_while_waiting_stays_deferred_while_the_cell_is_still_suspended`,
`the_state_is_waiting_only_for_a_recreation_or_a_creation`) were repeated 30 times without failures; that statement does not
cover the test added later.

## Dependencies

- AC-CELL-007.2 (`partial`): missing "the container accepts new children while it waits" with reason `Recreation` (Q-SUP-11).
  This row needs from it only that a waiting restart exists and ends at the last death: implemented and recorded
  (`sv-mid-restart`, `rc-*`).
- AC-CELL-008.1 (`partial`): missing the `DeathWatchNotification` for non-local children while aborting and one spec assertion
  about `ask`. This row needs from it only that `Terminate` moves a waiting container to `Termination` and discards the stash:
  both implemented and recorded.

Mutants registered, not run (Q-X-23): `deferred-messages-run-after-the-rest-of-the-batch`, `a-retried-creation-is-not-a-waiting-state`.
