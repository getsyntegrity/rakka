# S-C1 — exception classification during `close()` (AC-SCH-009, Q-SCH-10 (a)), revised RED

Base `5490c95f` (tree `24a08637`), Pekko 2.0.0 `9fbd2283`, branch `slice/sch-009-s-c1-close-classification`, worktree
`rakka-wt-sch009-c1-r2`. Supersedes candidate `8a9dc0e3` (kept untouched, its stage B never ran). Budget: 400 lines.
Closes no row and no `SCH-RC-*` case. Deterministic runs are external.

## Owner decisions for this slice (2026-12-12)

- `reports=0` of `SCH-RC-01` is not a Rakka expectation; `reports` is excluded from that functional comparison.
- `SCH-RC-03` is the evidence of the diagnostic and of the preserved cause.
- Scheduler behaviour is compared apart from `whenTerminated`. D4 (a): a termination failure cannot become success.
- No change to `termination.rs` or the public API; no Java exception wrappers without a stated semantic obligation.
- Native diagnostics use `tracing` 0.1 (no SLF4J/Logback/MDC, no facade, no global subscriber, no new dependency);
  EventStream and ActorEventBus contracts are preserved. Q-SCH-14 stays on HOLD.

## Contract (`LightArrayRevolverScheduler.scala:188-197`, `runTask` of `close()`)

| Thrown by a `TaskRunOnClose` | Pekko | Rakka (GREEN) |
|---|---|---|
| `SchedulerException` | ignored, next runs | `is_a("org.apache.pekko.actor.SchedulerException")`: nothing published, no `tracing` event |
| `InterruptedException` | `close()` fails, rest not run | `is_interruption()` → `Err(cause)` |
| `NonFatal` | `log.error(e, "exception while executing timer task")`, next runs | existing `ErrorEvent` **and** a `tracing` error |
| fatal | `close()` fails, rest not run | `Err(cause)` |

`log.error` publishes `Logging.Error` on the EventStream (`SCH-RC-03`), so the `ErrorEvent` is contractual; `tracing` adds to it
and never replaces it. Fatal is decided on `Throwable` class names only (`VirtualMachineError`, `ThreadDeath`, `LinkageError`,
`ControlThrowable`), locally in `scheduler.rs`. A panic that is not a `Throwable` stays a `RuntimeException` (`throwable_of`),
hence non-fatal. OOM, stack overflow and a double panic abort the process: no parity is claimed (Q-SYS-2, AC-SYS-015).
Tasks left after an abort are released with `drop_guarded`, never run.

Protected (AC-SCH-014): `run_timer`, `Stopping`, `Pending`, `stopped.wait`, `timed_out`, the join. Only the loop of `close()` changes.

## Tests (`scheduler_tests.rs`) and expected RED

| Id | Layer | Test | RED on current code |
|---|---|---|---|
| TH | unit | `a_scheduler_exception_on_close_is_ignored_silently_…` | `:1316`, an `ErrorEvent` is published |
| TI | unit | `an_interruption_on_close_aborts_it_with_that_cause_…` | `:1331`, `close()` is `Ok` |
| TJ | unit | `every_fatal_root_aborts_close_…` | `:1359`, `close()` is `Ok` |
| TL | unit | `only_a_non_fatal_failure_on_close_is_a_tracing_error_with_its_cause` | `:1434`, no `tracing` event |
| TK1 | integration | `closing_a_real_system_publishes_each_non_fatal_failure_…` | `:1512`, `errors=2` |
| TK2 | integration | `closing_a_real_system_stops_running_tasks_after_an_interruption_…` | `:1525`, `ranOfTasks=3/3` |

Positive controls (pass before and after): `failures_on_close_are_logged_by_the_system_and_the_next_tasks_still_run`,
`a_close_that_times_out_is_reported_and_the_system_still_terminates`,
`close_runs_once_only_the_pending_run_on_close_tasks_of_the_wheel_and_of_the_queue`.

TL captures with `with_default` and runs alone in a child process (the callsite interest cache is process-wide). TK1/TK2 do not assert
`tracing`, because a real system closes on another thread and no global subscriber is allowed.

## Traceability TK1 / TK2

| Golden | Compared | Excluded, and where it is owed |
|---|---|---|
| `SCH-RC-01` (TK1) | `ran`, `ordinaryRan` | `reports` (cause of 0 unknown; diagnostic covered by `SCH-RC-03`); `terminated` (AC-SYS-005) |
| `SCH-RC-03` (TK1) | `errors`, `forSchedulerException`, message, cause, cause of cause | `source` (the oracle's own logger); `sameInstance` (Rust values: equality with the thrown value) |
| `SCH-RC-02` (TK2) | `ranOfTasks=1/3` | `reports`, `terminated` and its chain (S-C1t) |

Boundary: `SCH-RC-03` builds a scheduler over a live system; TK1 uses the system's own scheduler. `schedule_task` is
`pub(crate)` until S-B1, so TK1/TK2 live in the crate. `SCH-RC-*` stay in the harness `PENDING`; GREEN updates its reason.
The golden lines are already integrated (S-C1-0, stage A 9/9 at `82bc4a2b`, same `oracle/` tree): no new oracle run.

## Pending termination obligations (not in this slice)

S-C1t, owner row AC-SYS-005: `whenTerminated` must fail after an interrupted or fatal `close()`, keeping the original cause.
`termination.rs` reports the `Err` and completes `Ok`. Which links of the oracle's chain are contractual is undecided. The
Owner authorised reopening AC-SYS-005 as `partial` in a separate documentary change. Next free id: `Q-SYS-9`.

## Independent review of `163d37ec` (CHANGES-REQUIRED, no production defect)

M-1, no test of the guarded release: `an_aborted_close_releases_…`, added after GREEN (regression, no RED). Budget raised
by the Owner to 450 lines, this slice only. Pending minor findings: the cause chain and `log_source` in diagnostics.

## Mutants (14, selected by the reviewer; plan outside the repository, `mutation-plan-r2`)

C1-M1 SchedulerException published · M2 it breaks the loop · M3 interruption non-fatal · M4 no `LinkageError` · M5 `Ok`
after aborting · M6 no `tracing` error · M7 no `publish_error` · M8 exact class instead of `is_a` · M9 unguarded release
(`for_each(drop)`: deleting the line trips `while_let_on_iterator` first) · a2-M6, M8–M11 adapted, same defects.

## Status

- [x] Base and Pekko pin verified; isolated worktree.
- [x] RED tests written.
- [x] External run of `bc46b260`: not a RED, 14 name-resolution errors (three `use tracing::…` lines missing); fixed. Not recompiled.
- [x] External RED observed on `985efbca` (6 planned failures, 3 controls pass; `evidence-red-20261212T105409Z`).
- [x] GREEN written (Owner GO); not compiled or run in the session.
- [x] External GREEN of `163d37ec` (`evidence-green-20261212T111825Z`); independent review: CHANGES-REQUIRED.
- [x] M-1 test and TL isolation written; not compiled or run in the session.
- [ ] External GREEN of the new candidate, gate, the 14 mutants, review of the results.

Tools: `rust-anything map` reports no Rust port and `analyze` does not accept Rust, so sources were read directly. Knowledge
kit not used (no verified release of this base).
