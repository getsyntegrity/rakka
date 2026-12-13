# S-C2-0 — oracle evidence for the recovery of the scheduler's timer thread (AC-SCH-009)

Base `d23b1170` (tree `dcd22867`), Pekko `9fbd2283`, branch `slice/sch-009-s-c2-0-recovery-oracle`. Spec
`S-C2-0-SPEC.md` (SHA256 `09657c12df1b6e3f0667eedff0003e8ef31555fdda1144c2463ac99a8521b736`), predictions
`99bef5100f961afe1c8f945d2eb79ed10d17a629f8106cdad1dd5bc681809d8e`, ratified by the Owner (`OWNER-SC2-0-20261213`).
Budget: 400 changed lines. No production Rust, public API or contract row changes.

**Scope of the ratification.** Source candidate only. Not authorized: external recording, certification, push,
pull request, merge. The runner contract is not ratified. The `run_1`/`run_2` lines of the authorization record are
the specification's schema; they do not lift this.

Replay exception (OD-2): `SCH-TR-01` to `SCH-TR-04` only. Recording from Pekko stays mandatory.

## Source candidate

- [x] Recovery harness and four cases in `SchedulerOracle.java`, registered after `SCH-RC-03`
- [x] Four ids in `cases/oracle-ids/scheduler.txt`, in the oracle's order
- [x] Four `PENDING` entries: S-C2-2 will compare 01 and 02, S-C2-3 03 and 04; no comparison exists yet
- [x] Review observations: uncaught failures are keyed by thread number; killer tasks record nothing

No golden line is written by hand: `cases/oracle-only/scheduler.golden` is written only by run 1. The predictions are a
stop rule.

Consumers checked: `tests/recorded_pekko.rs` (ids must be recorded or `PENDING`: satisfied without golden lines);
`actor/scheduler_tests.rs` `golden(id)` (looks up by prefix, no new ids used); `tools/parity/make_oracle_cases.py`
(records only ids that the Rust harness lists, so it adds no case for these); `tools/gates/gates.py` (`cases/` is a
gate input). `scripts/` reads neither file.

## Not verified

Nothing was compiled, formatted, tested or run: deterministic runs are external. No RED is claimed, since no behaviour
changes. The overrides of `getShutdownTimeout` and `Thread.start` and the Java typing are checked by run 1's build.
