# Phase 200: supervision, restart and DeathWatch

Independent review: PASS (2026-11-30) for the branches `slice/classic-200-supervision-b-1` to `-b-15`: `-b-1` to
`-b-12` were reviewed with changes, which the later branches fixed, and the re-review passed. Paths are under `actor/src/main/scala/org/apache/pekko/actor/`. Expected values:
Pekko 2.0.0 through `oracle/run.sh supervision` (JDK 17).

## Slice 1: AC-SUP-006.2 (closes), Q-SUP-2

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| a window of at least zero with no limit counts as a limit of 1 (A3, A4) | `FaultHandling.scala:61` | `RestartCount::request_at` | `a_window_without_a_limit_..` (unit, `classic_restart_window.rs`) | `sup-window-only`, `sup-restart-stats` |
| the first request opens the window, it does not slide, `<=` is inside (A1) | `FaultHandling.scala:66-81` | `request_in_window` | `the_window_opens_at_the_first_request_..`, `the_restart_beyond_the_limit_..` | `sup-window-limit` |
| the first request after it: count 1, new window, granted (A2) | `FaultHandling.scala:82-86` | `request_in_window` | `a_closed_window_starts_the_count_again` | `sup-window-reset`, `sup-window-zero-length` |
| `Duration.Inf` and a negative window are no window | `FaultHandling.scala:302-303` | `within_time_range: None`; a `Duration` cannot be negative | `without_a_window_the_count_is_never_reset` | `retries-window` (golden) |
| whole milliseconds, capped at `Int.MaxValue` | `FaultHandling.scala:550,662-663` | `window_millis` | `the_window_pekko_keeps_for_a_duration`, `the_window_is_whole_milliseconds_..` | `cases/oracle-only/restart-window.golden` |
| `maxNrOfRetries == 0` refuses before the window; the count is a JVM `Int` | `FaultHandling.scala:56,68` | `request_at` | `zero_retries_open_no_window`, `the_count_inside_a_window_wraps_..` | `sup-window-zero-retries`, `sup-restart-stats` |
| one for one and all for one apply it to their children | `FaultHandling.scala:554-565,667-679` | `cell.rs` `process_failure` | `all_for_one_applies_the_window_rule_..` | `sup-window-all-for-one` |

RED: `cargo test -p rakka-actor --test classic_restart_window`: `E0599 no method named with_within_time_range` (and
`with_max_nr_of_retries`); `--lib supervision::tests`: `E0425 cannot find type RestartCount`, `E0609 no field within_time_range`.
GREEN: lib 18 passed, `classic_restart_window` 5 passed.

Q-SUP-2 was approved by the Owner on 2026-11-30 (option a, "saturate as Pekko 2.0.0"): the cap is `Int.MaxValue`
milliseconds, as 2.0.0 does it, not the `u64` of the old card. The coordinator registers the decision and updates the card.

Public API: `OneForOneStrategy` and `AllForOneStrategy` gain the field `within_time_range: Option<Duration>` (**breaking** only
for a struct literal; there is none in the repository). Additive: `with_within_time_range`, `OneForOneStrategy::
with_max_nr_of_retries`, `SupervisorStrategy::within_time_range`, `supervision::ChildRestartStats`.

Mutants registered, not run: `closed-window-refuses-the-restart`, `closed-window-is-never-reopened`,
`window-without-a-limit-allows-none`, `window-is-not-capped`, `strategy-window-is-ignored`; the restart-limit patterns moved.

## Slice 2: Q-SUP-11 (d); AC-SUP-020, AC-CELL-007.2, AC-CELL-015.2 close; AC-SUP-013 partial

`SupervisorStrategy::Custom(Arc<dyn SupervisorHooks>)`. The built-in strategies implement the same trait, so the cell has
one path for the three. Scala's `super` is a call to a held strategy or to `default_handle_failure` / `default_log_failure`.

| Clause | Pekko | Rakka | Tests (`tests/classic_custom_strategy*.rs`) | Cases |
|---|---|---|---|---|
| `decider`, with the failed child as `sender()` (SUP-013 A2) | `FaultHandling.scala:331`, `dungeon/FaultHandling.scala:306` | `SupervisorHooks::decide` | `the_decider_sees_the_failed_child_as_sender` | `sup-hooks-sender` |
| `handleFailure`, false escalates the very cause (A3) | `FaultHandling.scala:365-392` | `handle_failure`, `default_handle_failure` | `a_death_pact_reaches_..`, `restart_resume_escalate_..` | `sup-hooks-death-pact`, `sup-hooks-escalate-and-throw` |
| `processFailure` with statistics and all children | `FaultHandling.scala:343,554-565,667-679` | `process_failure`, `ChildRestartStats`, `SupervisedChildren` | `every_failure_goes_through_..` | `sup-hooks-order` |
| `logFailure`, `loggingEnabled` | `FaultHandling.scala:394-427` | `log_failure`, `logging_enabled` | `logging_enabled_decides_..`, same | `sup-hooks-order` |
| `resumeChild`, `restartChild` are not overridable | `FaultHandling.scala:434-453` | `resume_child`, `restart_child` | `restart_resume_escalate_..` | `sup-hooks-escalate-and-throw` |
| what a hook throws is the supervisor's failure | `dungeon/FaultHandling.scala:305-325` | `cell.rs` `handle_failure`, `run_hook` | `restart_resume_escalate_..` | `sup-hooks-escalate-and-throw` |
| `handleChildTerminated` after the child left, may create one with the same name (SUP-013 A1, CELL-015.2) | `dungeon/FaultHandling.scala:327-345` | `handle_child_terminated` | `handle_child_terminated_can_create_..` | `sup-hooks-similar-kid` |
| what it throws is `Error` "handleChildTerminated failed" (SUP-020 A1, CELL-015.2 A2) | `dungeon/FaultHandling.scala:334-340`, `SupervisorMiscSpec.scala:160-162` | `cell.rs` `handle_child_terminated` | same | `sup-hooks-similar-kid`; `st-*` (the pending action goes on) |
| not called without an instance (the `Creation` wait) | `dungeon/FaultHandling.scala:335` | `current_strategy` returns `None` | `classic_supervision_specs.rs` (6 creation attempts, CELL-015.2 A1) | `cc-*` |
| a restart that waits still takes new children, which survive it (CELL-007.2) | `dungeon/Children.scala:181-188`, `ChildrenContainer.scala:150-226` | `Children::Terminating` | none beyond the case | `sup-hooks-kid-during-restart` |

RED: `cargo test -p rakka-actor --test classic_custom_strategy`: `E0432 unresolved imports SupervisedChildren,
SupervisorHooks, restart_child, resume_child`, `E0425 default_handle_failure`. GREEN: 6 passed.

Public API. **Breaking**: `SupervisorStrategy` has a third variant (exhaustive matches), and its methods
`max_nr_of_retries`, `decide`, `logging_enabled`, `is_all_for_one` are gone: a `Custom` strategy cannot answer them; the
fields of `OneForOneStrategy` / `AllForOneStrategy` carry the same values. No consumer outside the crate's own tests.
Additive: `SupervisorStrategy::custom`, `supervision::{SupervisorHooks, SupervisedChildren, default_handle_failure,
default_log_failure, restart_child, resume_child}`. A hook keeps state in interior mutability (the strategy is shared).

Not ported: `restartChild(child, null, ..)` (the cause is `&Throwable`): proposed Q-SUP-17. The `logClass` of what a custom
strategy logs is `strategy_class_name()` (default `org.apache.pekko.actor.SupervisorStrategy`), not a JVM subclass name.

Mutants registered, not run: `child-termination-hook-is-not-called`, `unhandled-failure-is-not-escalated`,
`restart-child-never-suspends-first`; twelve patterns moved from `cell.rs` to the hooks.

## Slice 3: AC-SUP-007 and AC-CELL-015.1 close; AC-DW-012 partial (Q-DW-2 (a))

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| siblings are restarted with `suspendFirst` (SUP-007) | `FaultHandling.scala:554-565` | `AllForOneStrategy::process_failure` | `classic_supervision_siblings.rs::a_healthy_sibling_is_suspended_..` | `o02`..`o08` |
| the children are walked in name order | `ChildrenContainer.scala:25-226` | `Children` (`BTreeMap`) | `a_strategy_walks_the_children_in_name_order` | `o02-restart-both` |
| the window of all-for-one | `FaultHandling.scala:549-550` | slice 1 | `all_for_one_applies_the_window_rule_..` | `sup-window-all-for-one` |
| a child with the name of a dead one is made and watched (CELL-015.1 A4) | `DeathWatchSpec.scala:247-254` | `Children` | `a_child_with_the_name_of_a_dead_one_..` | `h30`, `sup-hooks-similar-kid` |
| `isLocal`; watchers of other nodes are told first (DW-012) | `DeathWatch.scala:144-158` | `InternalActorRef::is_local`, `tell_watchers_we_died` | `death_notification_tests::watchers_that_are_not_local_..` | none: no remoting |
| `watching` is a map and `watchedBy` a set | `DeathWatch.scala:34-35` | `cell.rs` `CellState` | `a_watcher_is_notified_once`, `watch_protocol_tests` | `ww-*` |

The tests of slice 3 for SUP-007 and CELL-015.1 are characterization (the behaviour existed). RED for DW-012:
`cargo test -p rakka-actor --lib death_notification`: `E0407 method is_local is not a member of trait InternalActorRef`.

AC-DW-012 stays `partial`: there is no remoting, so no `AddressTerminatedTopic`, no subscription and no handling of
`AddressTerminated` (A1, A2, A4). Nothing claims remote parity. Public API: none.

Mutants registered, not run: `remote-watchers-are-told-last`; two patterns moved with the sets.

## Review fix: `restartChild` on a child that was not suspended

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| after `preRestart`, a mailbox that is not suspended is an `AssertionError` and the failure of that actor | `dungeon/FaultHandling.scala:120` | `cell.rs` `fault_recreate` | `restarting_a_child_that_was_not_suspended_fails_it` | `sup-hooks-restart-unsuspended` |

RED: `cargo test -p rakka-actor --test classic_custom_strategy_children restarting_a_child`: left `"b restarted"`, right
`"decide java.lang.AssertionError .."`. GREEN: 4 passed. As in Pekko the failed instance keeps its place with its behavior
stack cleared (see the next section). `faultCreate` has the same assertion in Pekko and no public path
reaches it unsuspended here.
One test changed: `a_restarted_user_or_system_guardian_keeps_its_children` sent a bare `Recreate`; it now sends the
`Suspend` first, as a supervisor does.

Mutant registered, not run: `restart-of-an-unsuspended-actor-goes-on`.

## Review fix: the order of `watching` and `watchedBy`

Both are found by reference and walked in the order of registration (`watching.rs` `InsertionOrdered`): the order of
`Unwatch` and of the notifications is Pekko's up to four entries (its immutable `Map` and `Set`), and deterministic beyond,
where Pekko states none. RED: `watchers_are_notified_and_watched_actors_unwatched_in_registration_order` listed
`["n1", "n7", "n2", ..]` for `["n0", "n1", "n2", ..]`. Mutant registered, not run: `death-watch-walks-newest-first`; two
patterns moved.

## Review: AC-SUP-013 stays partial; clause maps of AC-CELL-015.1 and 015.2

AC-SUP-013 stays `partial` while Q-SUP-17 (proposed) is open: `restart_child` and `resume_child` need a cause. AC-SUP-020
closes under Q-X-25: it needs the overridable `handleChildTerminated` only, not the missing clause. Q-SUP-18 (proposed): the
accessors removed from the enum cannot come back without changing their return types, so they were not restored.

### AC-CELL-015.1

| Clause | Code | Test | Recorded case |
|---|---|---|---|
| states Empty, Normal (by name), Terminating (children to die, reason), Terminated | `children.rs` `Children`, `SuspendReason` | `children.rs` tests; `a_strategy_walks_the_children_in_name_order` | `o02-restart-both` |
| a name is reserved until `initChild` or `unreserve` | `reserve`, `init_child`, `unreserve` | `init_child_registers_only_a_reserved_name`, `a_reserved_name_is_not_a_child` | `cn-reserved-name`, `mb-0034` |
| it is freed only after the death notification of the child | `cell.rs` `handle_child_terminated` | the case, replayed by `recorded_pekko.rs` | `cn-terminated-unprocessed-keeps-name` |
| the three refusals and their texts | `reserve` | `reserving_while_terminating_gives_the_texts_pekko_gives`, `a_terminated_container_refuses_names` | `cases/oracle-only/child-reservation.golden`, `cn-duplicate-in-one-message` |
| the last child to die: Terminated for a termination, Normal otherwise | `Children::remove` | `the_reason_of_a_wait_comes_with_the_last_dying_child` | `h16-post-stop-spawn-no-children`, `h30-reuse-name-watch-barrier` |
| normal only without a reason or for a user request | no `isNormal`: a `Recreate` or `Resume` is deferred while the cell waits (`sysmsg.rs` `is_deferred_in`), `is_terminating` covers termination | `deferred_system_message_tests` | `sv-mid-restart`, `rc-resume-mid-restart` |
| A1 stop and create the same name at once is refused | `reserve` | the case, replayed by `recorded_pekko.rs` | `cn-stop-then-recreate-same-turn` |
| A2 after `Terminated` the name makes a new instance | `remove` | `reused_name_has_equal_path_but_is_a_different_reference` | `h30-reuse-name-watch-barrier`, `h31-reuse-name-child-gone-barrier` |
| A3 `handleChildTerminated` may create the same name | `handle_child_terminated` | `handle_child_terminated_can_create_..` | `sup-hooks-similar-kid` |
| A4 a child with the name of a dead one is watched again | `Children` | `a_child_with_the_name_of_a_dead_one_..` (port of `DeathWatchSpec.scala:247-254`) | none |

### AC-CELL-015.2

| Clause | Code | Test | Recorded case |
|---|---|---|---|
| the reason is returned when the container stops waiting | `Children::remove` | `the_reason_of_a_wait_comes_with_the_last_dying_child` | `sup-hooks-kid-during-restart` |
| none while another child is still dying | `Children::remove` | same | none: not observable alone |
| `Recreation` goes to `finishRecreate` | `cell.rs` `handle_child_terminated` | `classic_supervision_specs.rs` | `r07-restart-stops-children`, `cc-restart-replaces` |
| `Creation` goes to `finishCreate` | same | `classic_supervision_specs.rs` (6 creation attempts, A1) | `cc-spec-named` |
| `Termination` goes to `finishTerminate` | same | the cases, replayed by `recorded_pekko.rs` | `h10-stop-parent-system-stop`, `h16-post-stop-spawn-no-children` |
| `UserRequest` does nothing | same | the case, replayed by `recorded_pekko.rs` | `h13-stop-middle-keeps-siblings` |
| A2 a child made in the hook while the parent stops is refused and logged | `handle_child_terminated` | `handle_child_terminated_can_create_..` | `sup-hooks-similar-kid` |

AC-CELL-015.2 lists AC-CELL-008.1 (`partial`) as a dependency. It needs from it that a termination waits for the children and
finishes with the last one, which is done; none of the missing items of 008.1 (the notification resent for non-local children
on abort, its A1 through `ask`, its A3) takes part in any clause above (Q-X-25).

## Re-review: a `Resume` after that failure

Not independently reviewed: this section and its changes (`slice/classic-200-supervision-b-16`).

| Clause | Pekko | Rakka | Tests | Cases |
|---|---|---|---|---|
| the stack stays cleared, and the next user message fails with `NoSuchElementException` "head of empty list" | `ActorCell.scala:609,737-740` | `cell.rs` `process_message`, `BehaviorStack::is_empty` | `a_resume_after_that_failure_leaves_the_actor_without_a_behavior` | `sup-hooks-restart-unsuspended-resume` |

RED: left `"b pong"`, right `"decide java.util.NoSuchElementException head of empty list"`. GREEN: 5 passed.

`watch_protocol_tests::up_to_mark` now marks twice: one mark could overtake the system messages still queued (a test race,
reproduced by the reviewer). Pekko's order of `watching` / `watchedBy` holds only while the collection never held more than
four entries; `a_watch_made_again_goes_to_the_end_of_the_order` (characterization) adds unwatch and watch again.

Mutant registered, not run: `a-cleared-behavior-stack-runs-receive`.
