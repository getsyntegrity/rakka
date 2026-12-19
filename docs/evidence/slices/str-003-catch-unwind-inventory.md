# STR-003, criterion 6: inventory of `catch_unwind` in `crates/rakka-actor/src`

Taken at the commit that closes STR-003 (the lines are the ones of that tree). Production sites only; the ones in `#[cfg(test)]` code are not listed.
Every site continues, reports or contains a real panic: none turns a returned error into a panic (criterion 7), and each
`resume_unwind` continues a payload caught in the same function (criterion 2, checked by search).

Categories:

- A. Code of the user becomes a `Failure`: a callback, factory, hook or task of the user panics; the panic is the failure of the actor, or is reported.
- B. Code of the user outside an actor, or a task of the system: a task or callback panics on a thread of the system; it is reported, or dropped for a task of the pool as before the migration, and the next one runs.
- C. Queue, executor or subscriber of the user in a send or a turn: what it throws is contained and the turn goes on; it is reported where the runtime has a report for it (`system_dispatch`, `enqueue_user`, `run_mailbox`, `restart_survivor`), and only dropped by the guards of `scheduler.rs:228`, `event/mod.rs:315`, `cell.rs:1188` and `cell.rs:1539`, as before the migration. Q-MBX-17 (a) is about the failures of the user's queue and says nothing of those four guards.
- D. Ordered teardown: each step of a termination runs even if the one before it panicked; at the end the panic of the step that ran last is raised again, as nested `finally` blocks do.
- E. Drop of a value of the user: a `Drop` that panics does not cut a transition short and does not abort the process.
- F. Restore and raise again: the state is put back, then the panic goes on.

## How the column "Panicking test" was obtained

Retrospective evidence, taken after the code was written; it is not a RED log. A temporary build, outside the repository and never committed,
replaced `catch_unwind` with a function that records the call site (`#[track_caller]`) whenever the closure ended in a panic. The whole
`cargo test -p rakka-actor` ran with it, then the test binaries that reach the sites ran again with `--test-threads=1 --nocapture`, so each
record is attributed to the test that was running. A site is listed only if a test made its closure panic. Seven sites had none: the tests
marked (new) in `actor/death_notification_tests.rs` below were added for them (they pass on the unchanged production code, which they
characterize), and the same build recorded each of the seven. After review C4, one more test fixes which panic reaches the caller when
two steps of `finish_terminate` panic (`when_two_steps_of_finish_terminate_panic_the_last_one_reaches_the_caller`, killed by the mutant
that reverses the order), and the test of the emergency stop with a panicking `finish_terminate` now holds a child, so that its check of
the cleared children can fail (killed by the mutant that does not clear them).

## Sites

| Category | Site (function, line) | Test that panics there |
|---|---|---|
| F | `util/switch.rs` `transcend` `:102`, `resume_unwind` `:104` | `util::switch::tests::revert_when_exception` |
| B | `dispatch/dispatcher.rs` `start_spawning` `:217` | `classic_dispatcher_threads_lost::losing_every_dispatcher_thread_drops_the_queued_work_and_refuses_more` |
| E | `actor/cell.rs` `drop_guarded` `:118` | `classic_current_message::a_failed_message_whose_drop_panics_does_not_wedge_the_actor` |
| A | `actor/cell.rs` `created_for` `:143` | `classic_exception_actor::a_creation_failure_names_the_actor_that_could_not_be_made` |
| A | `actor/cell.rs` `install_actor` (`class_name`) `:551` | `classic_class_name_panic::an_actor_whose_class_name_panics_works_and_is_reported_by_its_type` |
| A | `actor/cell.rs` `new_instance` `:568` | `classic_constructor_children::a_panic_in_the_factory_after_it_made_a_child_stops_the_child_with_the_actor` |
| C | `actor/cell.rs` `system_dispatch` `:667` | `restart_send_tests::a_restart_send_the_executor_throws_from_is_reported_by_that_send_and_the_others_restart` |
| C | `actor/cell.rs` `enqueue_user` `:679` | `classic_queue_spi_failure::an_enqueue_that_throws_does_not_reach_the_caller_of_tell` |
| C | `actor/cell.rs` `run_mailbox` (turn) `:705` | `classic_queue_spi_failure::a_dequeue_that_throws_is_reported_as_uncaught_and_the_actor_goes_on` |
| C | `actor/cell.rs` `run_mailbox` (re-registration) `:715` | `classic_queue_spi_failure::a_has_messages_that_throws_after_a_turn_leaves_the_mailbox_idle` |
| A | `actor/cell.rs` `process_all_system_messages` `:761` | `classic_fault_propagation::a_system_message_that_throws_after_a_failed_child_does_not_suspend_that_child_again` |
| A | `actor/cell.rs` `with_actor` `:827` | `classic_around_hooks::around_receive_gets_the_current_behavior_and_decides_whether_it_runs` |
| A | `actor/cell.rs` `fail` `:852` | `classic_emergency_stop::a_failure_whose_handling_fails_stops_the_actor_and_its_children` |
| D | `actor/cell.rs` `emergency_stop`, stopping the children `:899` | `death_notification_tests::a_child_that_panics_when_stopped_does_not_keep_an_emergency_stop_from_finishing_the_termination` (new) |
| D | `actor/cell.rs` `emergency_stop`, `finish_terminate` `:906`, `resume_unwind` `:927` | `death_notification_tests::a_finish_terminate_that_panics_in_an_emergency_stop_still_clears_what_the_cell_held` (new) |
| A | `actor/cell.rs` `current_strategy` `:1069` | `classic_throwing_strategy::a_strategy_that_panics_on_a_child_failure_fails_the_supervisor_with_what_it_threw` |
| A | `actor/cell.rs` `run_hook` `:1132` | `classic_fault_propagation::a_system_message_that_throws_after_a_failed_child_does_not_suspend_that_child_again` |
| C | `actor/cell.rs` `publish_unguarded` `:1188` | `death_notification_tests::a_subscriber_that_panics_does_not_stop_the_publication_of_a_supervision_error` (new) |
| D | `actor/cell.rs` `resume_after_failure` `:1382`, `resume_unwind` `:1389` | `dispatcher_suspension_tests::a_panic_while_resuming_reaches_the_caller_and_the_failure_is_cleared_anyway` |
| C | `actor/cell.rs` `restart_survivor` `:1432` | `classic_fault_propagation::a_survivor_that_cannot_be_told_to_restart_does_not_leave_the_others_suspended` |
| D | `actor/cell.rs` `finish_terminate`, unregistering `:1504` | `classic_fault_propagation::a_dead_letter_that_cannot_be_published_while_terminating_does_not_leave_the_parent_waiting` |
| D | `actor/cell.rs` `finish_terminate`, telling the parent `:1506`, `resume_unwind` `:1527` | `death_notification_tests::a_parent_that_panics_when_told_does_not_keep_the_watchers_and_the_dispatcher_from_the_rest` (new) |
| D | `actor/cell.rs` `finish_terminate`, telling the watchers `:1514` | `death_notification_tests::a_watcher_that_panics_when_told_does_not_keep_the_parent_and_the_dispatcher_from_the_rest` (new) |
| D | `actor/cell.rs` `finish_terminate`, unwatching `:1515` | `death_notification_tests::a_watched_actor_that_panics_on_unwatch_does_not_keep_the_others_from_being_told` (new) |
| C | `actor/cell.rs` `detach_mailbox` `:1539` | `classic_queue_spi_failure::a_clean_up_that_throws_does_not_stop_the_termination` |
| A | `actor/cell.rs` `attach_child_made_by` `:1684` | `classic_mailbox_spi_failure::a_mailbox_type_that_throws_while_it_is_selected_fails_actor_of_the_same_way` |
| B | `actor/termination.rs` `run` `:108` | `termination::tests::a_failing_callback_is_reported_and_the_others_still_run` |
| E | `actor/watching.rs` `drop` `:100` | `classic_watch_with::a_termination_message_whose_drop_panics_does_not_wedge_the_watcher` |
| B | `actor/execution_context.rs` `execute` `:34` | `classic_actor_context::a_task_of_a_dispatcher_that_fails_does_not_take_the_thread_with_it` |
| B | `actor/scheduler.rs` `execute`, task `:206` | `scheduler_tests::a_due_internal_task_runs_on_the_timer_thread_and_reports_its_own_failure` |
| C | `actor/scheduler.rs` `execute`, send `:228` | `scheduler_tests::a_send_that_panics_ends_the_repetition` |
| B | `actor/scheduler.rs` `start`, timer thread `:327` | `scheduler_tests::a_failure_before_any_close_leaves_the_scheduler_as_in_pekko` |
| B | `actor/scheduler.rs` `start`, its report `:332` | `scheduler_tests::a_fatal_failure_of_a_subscriber_leaves_close_waiting_until_it_times_out` |
| B | `actor/scheduler.rs` `close`, pending task `:547` | `scheduler_tests::a_panic_on_close_is_reported_whatever_it_is_called_and_the_next_tasks_run` |
| E | `actor/failure.rs` `drop` `:289` | `failure_tests::a_drop_whose_panic_payload_panics_too_does_not_keep_later_failures_of_the_thread` |
| C | `event/mod.rs` `report_dispatch_failure` `:315` | `death_notification_tests::a_subscriber_that_panics_does_not_stop_the_report_of_a_dispatch_failure` (new) |

Tests without a crate prefix are in `crates/rakka-actor/src/actor/` (integration tests of `crates/rakka-actor/tests/` carry their file name). `rakka_actor::actor::cell::` is left out of the names above to keep the table readable.

Not an inventory of the old model: nothing here recognizes a value thrown by old code, and no site reads a class name.
