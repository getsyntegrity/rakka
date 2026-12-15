# S-C2-A2-O-1 — differential evidence of A2 (AC-SCH-009)

Pekko `9fbd2283`, branch `slice/sch-009-s-c2-a2-o1-differential`. Contract `S-C2-A2-O-CONTRACT-r2.md`
(SHA256 `1e71b69d82c7790ec4045fa9d6264b996ea87f606f4ec4f4f99f6bd3417ae1df`), authorization `OWNER-SC2-A2-O-20261215`.
Cases `SCH-TR-05, 06, 07, 10`. At most 400 changed lines against the integration base; no production changes.

## Bases

- Original implementation base: `73c9713e` (tree `5d011b63`). The implementation commits, the recording and the JVM
  evidence were produced on it (C1 `978072af`, golden commit `a7510200`).
- Current certified integration base: `51bde807e9111ab77b7f6732c40c4f203cdd2657` (#739, feat/pekko-rust-pilot-migration).
  The candidate merges it (`378b0393`, tree `92029425`). The slice budget is counted against this base.

## Acceptance criteria

- [x] Oracle scripts in `SchedulerOracle.java`; the output of `SCH-TR-01..04` unchanged (their golden lines equal the recorded runs)
- [x] Ids and `PENDING` entries (replay exception OD-2, extended); `ids.txt` equals `cases/oracle-ids/scheduler.txt`
- [ ] Strict comparisons in `scheduler_tests.rs`; no existing assertion weakened (written and read statically; not yet run on the integrated candidate)
- [x] External JVM run: record from Pekko, golden, seal (see Evidence)
- [ ] Integrated Rust verification of the candidate (targeted tests and `recorded_pekko` on the final SHA)
- [ ] Independent review naming SHA and tree
- [ ] Full certification (PR gate)
- [ ] M10 execution (mandatory on O-1 by the Owner)
- [ ] Merge (the Owner's)

## Evidence

- JVM differential evidence of C1 `978072af`: 8 cases (`SCH-TR-01..04, 05, 06, 07, 10`) x 3 JVMs, 24/24 runs identical
  to each other and to the golden line; verdict `O1_DIFFERENTIAL_PASS previous_failed_runs=0`. The golden is in
  `cases/oracle-only/scheduler.golden` (commit `a7510200`). The JVM inputs (oracle, ids, harness) of the candidate are
  byte-identical to C1, so the recording stays valid.
- Evidence manifest: 72 files, `shasum -c SHA256SUMS` 0 not OK; sha256 of `SHA256SUMS` = `8db4be69bf984b32ac03e5e1107b36c4362e7bb26e88c956d6e499a3cebe22c5`.
- Historical negative controls on C1 (not on the candidate), 6/6 failed as expected: golden with `Y, W` swapped makes
  `SCH-TR-10` and `SCH-TR-06` fail (2); the `scheduler.rs` of `3d0be04a` makes the four comparisons fail (4).
  They show the comparisons discriminate; they do not certify the candidate.
- Pending on the candidate itself: the targeted Rust run, the independent review, the PR gate and M10. Nothing here claims they passed.

Uncaught failures (D1): Pekko's are in the `evidence:` segment of each golden (`uncaught=`); Rakka has no handler,
so there is nothing to record. The difference stays open for AC-SCH-015 / AC-SYS-015. No inventory row changes.
