# S-B0'a — internal scheduler tasks and run-on-close (AC-SCH-009 C2-C5)

Base `b81b52fc` (tree `6b63b15d`), Pekko `9fbd2283`, branch `slice/sch-009-run-on-close-b0a`. Q-SCH-8 (a) and Q-SCH-9 (a)
approved by the Owner on 2026-12-10; C1 (`shutdown-timeout`) stays in AC-SCH-009 for S-B0'b. Budget: 400 changed lines.

Tests in `crates/rakka-actor/src/actor/scheduler_tests.rs`, manual time, no sleeps. Deterministic runs are external.

Split approved by the Owner on 2026-12-10: S-B0'a1 (internal tasks, TE, TF) and S-B0'a2 (run-on-close, Q-SCH-8).

S-B0'a1:
- [x] R1 compile RED: TE, TF against the missing `schedule_task`/`InternalTask`/`Scheduler::start(events)`
- [x] G1 `Job`, `InternalTask`, `schedule_task`, signed `enqueue`, inline `execute`; TE, TF green (after the E0509 fix)
- [x] REFACTOR: test-only `expect(dead_code)` on `InternalTask::on_close` (Clippy); focused GREEN with fmt and Clippy
- [ ] Review F3/F4: TE checks every tick with delays one nanosecond past whole ticks (`round_up`); TF's refused tasks
  flag a run. Test-only, no RED claimed: sensitivity comes only from external mutants m7, m8. F5: no stale wording
- [ ] Gate, independent review (standalone report), reviewer's mutants

S-B0'a2: worktree `rakka-wt-sch009-b0a2`, branch `slice/sch-009-run-on-close-b0a2`, base `71de4e67` (tree `73275202`, #722).
The TA-TG design was not found in writing (archive, pending dir, Engram): the tests follow the Owner's brief of 2026-12-10.
- [x] R2 behavioural RED, all in `scheduler_tests.rs` (compile against the a1 API; external run):
  - TA `close_runs_once_only_the_pending_run_on_close_tasks_of_the_wheel_and_of_the_queue`: the timer is held inside a
    send until `close()` unparks it, so one set is in the wheel and one in the queue; counts, cancel states, repeated close
  - TB `every_task_accepted_while_the_scheduler_closes_runs_and_then_200_are_refused` (A2): synchronised by the first
    acceptance, the return of `close()` and the submitter's join, which needs 200 refusals
  - TC `a_task_cancelling_itself_while_it_runs_on_time_or_on_close_is_told_false`: the on-time part is a guard that
    already passes (no RED claimed for it); the on-close part is RED
  - TD `failures_on_close_are_logged_by_the_system_and_the_next_tasks_still_run`: whole `ErrorEvent`s, causes included
  - TG `close_runs_its_tasks_on_the_caller_with_no_lock_held_and_refuses_what_they_schedule`
- [x] G2 `TimerTask::claim_if`, `close()` claims and runs the pending run-on-close tasks (wheel, then queue) on the caller with
  no lock held, logging failures as `ActorSystemImpl(<name>)`; the test-only `expect(dead_code)` on `on_close` is removed (the
  `not(test)` ones on `Job::Run` and `schedule_task` stay until S-B1's shutdown action calls `schedule_task`; the one on
  `InternalTask` goes, because `close()` now reads it in the non-test build). Implemented in G2, corrected in G2b; external G2b
  GREEN observed (see Evidence)
- [x] REFACTOR: none needed. The diff is minimal (`claim_if`, `close()`, `run_timer` returns `clearAll`) and green; no
  production change made only to show a refactor phase
- [x] Package checks on `3db6f51b` (`s-b0a2-validate.sh docs`): five steps exit 0, nothing generated, 376 lines
  (`evidence-a2-docs-20261210T221155Z`)
- [ ] Package checks on `09d016c0` (`s-b0a2-validate-r1.sh docs`): five steps exit 0 (package tests 41 s), but 454 > 400
  lines with generated files: reverted, nothing committed (`evidence-a2r1-docs-20261210T233132Z`); not valid for later SHAs
- Owner budget exception (2026-12-10): «Autorizo como Owner una excepción puntual de 500 líneas para S-B0'a2, exclusivamente
  por documentación contractual y archivos generados. Sin cambios de producción ni tests. Los siguientes slices vuelven a 400
  líneas.» This slice only: ≤500 cumulative lines including generated files; lines above 400 are contractual or generated
  documentation; production and tests frozen at G2b `1b37343a`; timing limits unchanged. Applied by `s-b0a2-validate-r3.sh`
- [ ] Incremental review: no blocking defect in C2–C5, verdict CHANGES REQUIRED (R1–R3, documentation only); F1 and F3
  resolved for review through external evidence (G2b: 9/9 checksums, 34 passed; docs PASS above). R1: AC-SCH-009 note
  (Q-SCH-8 consequences, qualified guarantee, open divergences, SchedulerSpec 665-686 and 688-701). R2: Q-SCH-10 (exception
  classification, close() and timer paths) and Q-SCH-11 (timer-thread failure and recovery): option (a) of both accepted by the
  Owner on 2026-12-10 (`owner-decisions.tsv`), not implemented (S-B0'c, AC-SCH-015 slice); AC-SCH-015 records the dependency. Q-SCH-9 (b): wording not found, unresolved, for the Owner before S-B0'b
- [ ] External certification in a clean worktree: docs validation of the new candidate, full PR gate, replay, coverage ≥95 %,
  fmt, clippy, deny, package checks and the reviewer's mutants (`sch009-b0a2/mutation-plan-r1/`), ≤900 s together
- Test review, no test changed. The five R2 REDs are five distinct assertions with one shared cause (`close()` did not run
  run-on-close tasks), not five independent defects. TD: the three tasks are pushed while the timer waits, and one `mem::take`
  moves them together, so they sit in one bucket or all stay in the queue; the order asserted is FIFO inside one collection
  (`AbstractNodeQueue`, `clearAll` polls), not a cross-bucket order. TB: acceptance happens under the lock that `close()` sets
  `closed` under, and `close()` returns before the join, which argues accepted == executed for every interleaving with a live
  timer; the run only observes the one it hit (383), it does not prove them all. TA fixes the wheel/queue split
  deterministically; wheel-before-queue is this implementation's order, not a contract guarantee

## Evidence

| Step | Commit | Command | Result |
|---|---|---|---|
| R1 | `0e3201ad` | `cargo test -p rakka-actor --lib --no-run` | exit 101, 5 primary errors in `scheduler_tests.rs` (E0432, E0061, E0599 x3); accepted by the Owner. Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-r1-20261210T204244Z`; classifier false negative (note/help locations) reconciled in `reconciliation-r1-20261210T204449Z` |
| G1 | `e3d4eb53` | `cargo test -p rakka-actor --lib -- actor::scheduler_tests actor::guardian_failure_tests` | NOT-GREEN: build and fmt exit 0; tests and clippy exit 101, both E0509 at `scheduler_tests.rs:613` (test moved fields out of `Throwable`, which implements `Drop`). Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-g1-20261210T204726Z` |
| G1b | `040ffe19` (tree `cd18ab19`) | `g1b-green.sh`: same tests, build, fmt, clippy | GREEN accepted by the Owner: 28 passed, TE and TF ok once each, build and fmt exit 0, 8/8 checksums; clippy exit 101, `on_close` never read in the test build. Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-g1b-20261210T205011Z` |
| REFACTOR | `27e39bd2` | `cfg_attr(test, expect(dead_code))` on `on_close` | done |
| generate | `dff523af` | `s-b0a1-validate.sh generate` | FAILED: `check.py` exit 1, `upstream/pekko` not initialized; no commit made. The regeneration `f0da443a` was committed by hand, so its package checks were never observed. Evidence `evidence-a1-generate-20261210T210047Z` |
| GREEN | `f0da443a` | `s-b0a1-validate.sh green` | tests (TE, TF once each), build, fmt, clippy exit 0. Evidence `evidence-a1-green-20261210T210321Z`. Package checks still missing (review F1) |
| R2 | `c79d3a11` | `r2-red.sh` | 22 passed, 5 failed, each at its own assertion; verdict UNEXPECTED (classifier ERE `Err(Disconnected)` had unescaped parentheses). Evidence `rakka-pending-2026-12-10/sch009-b0a2/evidence-r2-20261210T220019Z`, unchanged; reconciled RED-AS-EXPECTED in `reconciliation-r2-20261210T220357Z` (no rerun) |
| style | `9d4c40cf` | none: the `fmt.log` diff of R2, by hand | layout only |
| G2 | `19708136` (tree `61b667e0`) | `g2-green.sh` | NOT-GREEN, only fmt and clippy: build and tests exit 0, 34 passed and TA–TG ok once each, 10/10 checksums. fmt exit 1: the `run_timer` signature at `scheduler.rs:527` fits on one line. clippy exit 101: unfulfilled `expect(dead_code)` at `scheduler.rs:102` (`InternalTask`, whose fields `close()` now matches and reads outside tests). Evidence `rakka-pending-2026-12-10/sch009-b0a2/evidence-g2-20261210T220539Z`, unchanged |
| G2b | `1b37343a` (tree `739fcb8a`) | `g2b-green.sh`: same criteria as G2, separate evidence directory | GREEN: fmt, build, tests, clippy exit 0 (1, 4, 0, 2 s); 34 passed, 0 failed, TA–TG ok once each; clean tree; 9/9 checksums verified. The diff removes that one expect and applies the fmt diff verbatim. No test or behaviour change. Evidence `rakka-pending-2026-12-10/sch009-b0a2/evidence-g2b-20261210T220826Z` |

No contract changes status in S-B0'a1: AC-SCH-001, AC-SCH-009 and AC-DSP-001 stay partial; AC-SCH-014 stays pending.
S-B0'a2 records C2–C5 evidence in the AC-SCH-009 note. It stays partial until C1 (S-B0'b, Q-SCH-9), the implementation of the
accepted Q-SCH-10 (a) and Q-SCH-11 (a), and S-B1's production integration; AC-SCH-015 stays pending on Q-SCH-11. No parity, approval or certification is claimed before
independent review and certification. Q-SCH-8 and Q-SCH-9 unchanged.
