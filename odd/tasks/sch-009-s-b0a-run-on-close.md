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
