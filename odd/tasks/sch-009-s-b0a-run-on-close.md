# S-B0'a — internal scheduler tasks and run-on-close (AC-SCH-009 C2-C5)

Base `b81b52fc` (tree `6b63b15d`), Pekko `9fbd2283`, branch `slice/sch-009-run-on-close-b0a`. Q-SCH-8 (a) and Q-SCH-9 (a)
approved by the Owner on 2026-12-10; C1 (`shutdown-timeout`) stays in AC-SCH-009 for S-B0'b. Budget: 400 changed lines.

Tests in `crates/rakka-actor/src/actor/scheduler_tests.rs`, manual time, no sleeps. Deterministic runs are external.

- [x] R1 compile RED: TE, TF against the missing `schedule_task`/`InternalTask`/`Scheduler::start(events)`
- [ ] G1 `Job`, `InternalTask`, `schedule_task`, signed `enqueue`, inline `execute`; TE, TF green
- [ ] R2 behavioural RED against G1: TA, TB, TC, TD, TG
- [ ] G2 `TimerTask::claim_if`, `close()` runs claimed run-on-close tasks with no lock held
- [ ] REFACTOR, gates, independent review (standalone report), reviewer's mutants

## Evidence

| Step | Commit | Command | Result |
|---|---|---|---|
| R1 | `0e3201ad` | `cargo test -p rakka-actor --lib --no-run` | exit 101, 5 primary errors in `scheduler_tests.rs` (E0432, E0061, E0599 x3); accepted by the Owner. Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-r1-20261210T204244Z`; classifier false negative (note/help locations) reconciled in `reconciliation-r1-20261210T204449Z` |
| G1 | `e3d4eb53` | `cargo test -p rakka-actor --lib -- actor::scheduler_tests actor::guardian_failure_tests` | NOT-GREEN: build and fmt exit 0; tests and clippy exit 101, both E0509 at `scheduler_tests.rs:613` (test moved fields out of `Throwable`, which implements `Drop`). Evidence `rakka-pending-2026-12-10/sch009-b0a/evidence-g1-20261210T204726Z` |
| G1 fix | next commit | test-only: clone `class`/`message` at `scheduler_tests.rs:613`; production, `Throwable` and assertions unchanged | pending external GREEN (`g1b-green.sh`) |

The Owner approved splitting S-B0'a into S-B0'a1 / S-B0'a2 on 2026-12-10.
