# S-C2-A2-O-1 — differential evidence of A2 (AC-SCH-009)

Pekko `9fbd2283`, branch `slice/sch-009-s-c2-a2-o1-differential`. Contract `S-C2-A2-O-CONTRACT-r2.md`
(SHA256 `1e71b69d82c7790ec4045fa9d6264b996ea87f606f4ec4f4f99f6bd3417ae1df`), authorization `OWNER-SC2-A2-O-20261215`.
Cases `SCH-TR-05, 06, 07, 10`. No production changes.

## Identities

- Original implementation base `73c9713e`; certified integration base `51bde807` (#739, feat/pekko-rust-pilot-migration).
- Recording commit C1 `978072af`; golden commit `a7510200`. These are the historical identities of the evidence below.
- Slice budget (contract section 6): `git diff --numstat --no-renames 51bde807 HEAD`, additions plus deletions, at most 400.
  Production: 0 lines. The count and the final SHA and tree are not written here (a documentation commit would change
  them); they are in the sealed external verification package, the review record and the PR.

## Acceptance criteria

- [x] Oracle scripts in `SchedulerOracle.java`; the output of `SCH-TR-01..04` unchanged (their golden lines equal the recorded runs)
- [x] Ids and `PENDING` entries (replay exception OD-2, extended); `ids.txt` equals `cases/oracle-ids/scheduler.txt`
- [ ] Strict comparisons in `scheduler_tests.rs`; no existing assertion weakened (read statically; run only on C1)
- [x] External JVM run: record from Pekko, golden, seal
- [ ] Integrated Rust verification of the final candidate
- [ ] Independent review naming the final SHA and tree
- [ ] Full certification (PR gate)
- [ ] M10 execution (mandatory on O-1 by the Owner)
- [ ] Merge (the Owner's)

## JVM evidence (C1)

Directory `~/workspace/pablogore/rakka-pending-2026-12-12/sch009-c2/evidence-o1-978072afa858-20261215T122908Z-Fdpc1N`.
72 files, `shasum -a 256 -c SHA256SUMS` 0 not OK; sha256 of `SHA256SUMS` `8db4be69bf984b32ac03e5e1107b36c4362e7bb26e88c956d6e499a3cebe22c5`;
`VERDICT` `O1_DIFFERENTIAL_PASS previous_failed_runs=0`. Golden sha256 `ddd68984…07ca`.

- Oracle: `mvn -q -f oracle/pom.xml package` exit 0 (3 s), `oracle/pom.xml` sha256 `5b0a38b4…a535`; then `oracle/run.sh scheduler-case`
  for each of `SCH-TR-01..04, 05, 06, 07, 10` three times: 24/24 exit 0, 0-1 s each (15 at 0 s, 9 at 1 s); the three runs of
  each case are identical and equal to the golden line.
- Toolchain as recorded: OpenJDK 17.0.21.0.3 (Homebrew), Maven 3.10.1, rustc 1.100.0 (0ef1bc386 2026-11-09), cargo 1.100.0,
  clippy 0.1.100, cargo-deny 0.21.0, Python 3.12.13, Darwin 27.2.0 arm64, `Cargo.lock` sha256 `4ab0b613…3896`, Pekko gitlink `9fbd2283`.
- On C1: fmt, clippy, deny, package check, the scheduler module (2 s), `recorded_pekko` (23 s) and the workspace (85 s) all exit 0.
- Not recorded: the case id passed to `oracle/run.sh scheduler-case` (the manifest keeps the command without it; the runs are named by case),
  the `JAVA_HOME` path, the Pekko jar version beyond the gitlink, and the environment variables.

## Negative controls on C1 (historical, not on the final candidate)

Six commands, each `cargo test --locked -p rakka-actor --lib -- --exact <test>`, each exit 101 with `test result: FAILED. 0 passed; 1 failed`
(`manifest.txt`; the manifest has exit codes and no per-control verdict label).

| control | alteration | test, failing assertion (`scheduler_tests.rs` of C1) |
|---|---|---|
| golden-tr06 | golden `SCH-TR-06`: `L1 received=1` -> `2` | `a_non_fatal_failure_that_leaves_the_publication_…` `:1972:5` `assert_eq` on the line |
| golden-tr10 | golden `SCH-TR-10`: `ran=[W, Y, …]` -> `[Y, W, …]` | `close_hands_over_the_wheel_…` `:2103:5` `assert_eq` on the line |
| production-1 | `scheduler.rs` replaced (+25/-60) | `a_failure_before_any_close_…` `:2054:5` first close `ok`, expected `TimeoutException` |
| production-2 | same | `a_non_fatal_failure_that_leaves_…` `:1935:5` close `Ok(())`, expected `Err(TimeoutException)` |
| production-3 | same | `a_fatal_failure_of_a_subscriber_…` `:1935:5` as production-2 |
| production-4 | same | `close_hands_over_the_wheel_…` `:2103:5` `ran=[]`, expected `[W, Y, R1, R2, F, Q1, Q2]` |

The two golden controls are two separate alterations of two golden lines (`golden-control.diff`), not one alteration. 6/6 is supported.
The record names no source for the replaced `scheduler.rs`, only `production-control.diffstat`; `3d0be04a` matches the
numstat but is not recorded as the source (unresolved as a record).

Uncaught failures (D1): Pekko's are in the `evidence:` segment of each golden (`uncaught=`); Rakka has no handler,
so there is nothing to record. The difference stays open for AC-SCH-015 / AC-SYS-015. No inventory row changes.
