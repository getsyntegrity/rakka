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

S-B0'a2 (not started):
- [ ] R2 behavioural RED: TA, TB, TC, TD, TG
- [ ] G2 `TimerTask::claim_if`, `close()` runs claimed run-on-close tasks with no lock held
- [ ] Remove the test-only `expect(dead_code)` on `on_close` (mandatory: `close()` reads it) and the `not(test)` ones once
  S-B1's shutdown action calls `schedule_task`

## Evidence

| Step | Commit | Command | Result |
|---|---|---|---|
| R1 | `0e3201ad` | `cargo test -p rakka-actor --lib --no-run` | exit 101, 5 primary errors in `scheduler_tests.rs` (E0432, E0061, E0599 x3); accepted by the Owner. Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-r1-20261210T204244Z`; classifier false negative (note/help locations) reconciled in `reconciliation-r1-20261210T204449Z` |
| G1 | `e3d4eb53` | `cargo test -p rakka-actor --lib -- actor::scheduler_tests actor::guardian_failure_tests` | NOT-GREEN: build and fmt exit 0; tests and clippy exit 101, both E0509 at `scheduler_tests.rs:613` (test moved fields out of `Throwable`, which implements `Drop`). Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-g1-20261210T204726Z` |
| G1b | `040ffe19` (tree `cd18ab19`) | `g1b-green.sh`: same tests, build, fmt, clippy | GREEN accepted by the Owner: 28 passed, TE and TF ok once each, build and fmt exit 0, 8/8 checksums; clippy exit 101, `on_close` never read in the test build. Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-g1b-20261210T205011Z` |
| REFACTOR | `27e39bd2` | `cfg_attr(test, expect(dead_code))` on `on_close` | done |
| generate | `dff523af` | `s-b0a1-validate.sh generate` | FAILED: `check.py` exit 1, `upstream/pekko` not initialized; no commit made. The regeneration `f0da443a` was committed by hand, so its package checks were never observed. Evidence `evidence-a1-generate-20261210T210047Z` |
| GREEN | `f0da443a` | `s-b0a1-validate.sh green` | tests (TE, TF once each), build, fmt, clippy exit 0. Evidence `evidence-a1-green-20261210T210321Z`. Package checks still missing (review F1) |

No contract changes status in S-B0'a1: AC-SCH-001, AC-SCH-009 and AC-DSP-001 stay partial; AC-SCH-014 stays pending.
