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

## S-C2-A1 — the wheel (RED)

Base `11b2317c`, branch `slice/sch-009-s-c2-a1-wheel`. Contract `S-C2-A-PARTITION-CONTRACT.md`
(SHA256 `c9f5704bc0699ed8947b862ddd1d9abf96889db301d480a2f1e179dfc1c35a98`), authorization `OWNER-SC2-A1-20261214`.
The wheel test comes unchanged from the joint RED `a4311a15` (never observed externally).

- [x] RED in `timer_wheel.rs`; control I1 in `scheduler_tests.rs` (not a RED: passes before and after GREEN)
- [x] External RED certification of `22424a8a`: `RED_CONFIRMED`, I1 passed; `SHA256SUMS`
      `7c7dd712bd9c48f766d71ae72bdec15f1cf6abc7e44cd6e12bf9f0535cfba5ef`
- [x] GREEN written (Owner's authorization of 2026-12-14): `advance` hands out one task, `set_aside`, `closed` read after
      the bucket. Assertions unchanged; `next_due` reduced to `wheel.advance()`
- [x] External GREEN certification of `9d48f872`: `GREEN_CONFIRMED`; `SHA256SUMS`
      `1deea77fe9078105f0aa3f7eded3cb541931355e84b1f3cd5d048e61fdaf4db6`
- [x] Independent review of `9d48f872`: `REQUEST CHANGES` (P2-1, order of `set_aside` untested); findings accepted by the
      Owner, who authorized correction R1
- [x] R1: `tasks_left_for_a_later_round_run_in_the_order_they_were_placed`, a positive control of existing behaviour (not a
      RED, not yet run); production code identical to `9d48f872`
- [ ] PR gate `APPROVED` for the final SHA (CA-7 waits for it)
- [ ] Mutant campaign `PASS` for the final SHA (the review's nine)

Pending external verification: `scheduler.rs` went from 4 of 343 uncovered lines (base) to 5 of 344 (`9d48f872`). The
saved coverage log has only per-file totals, so the extra line is not identified.

Implementation difference: the `VecDeque`s of the buckets and `set_aside` keep their peak capacity (`swap` moves it between
them). The base allocated the kept entries anew on each visit, and Pekko's `TaskQueue` is a linked `AbstractNodeQueue`
(`LightArrayRevolverScheduler.scala:382`). Memory only; no behaviour differs.

CA-2 and CA-3 are not met by this slice; no inventory row changes. `rust-anything` 5.2.0 does not analyse Rust or
Scala sources: both were read directly.

## S-C2-A2 — failure during close (RED)

Base `59067d9b`, branch `slice/sch-009-s-c2-a-recovery`. Contract `S-C2-A-PARTITION-CONTRACT.md` sections 3 and 5.
The four tests are the `scheduler_tests.rs` half of the joint RED `a4311a15`, unchanged (patch-id `d2a7480a`).

- [x] External RED certification of `97f2a390`: `RED_CONFIRMED`; `SHA256SUMS`
      `36b6d484885eaf0773329c002894da7ccc46e5303055cb37713121c69822e6d2`
- [x] P11 approved (`OWNER-SC2-A2-P11-20261214`), for a failure with no `close()` asked: what leaves the publication of
      L1 follows Pekko in A2 (first `close()` times out, the second is `Ok`); a publication that returns stays as today,
      pinned by no test, and its thread recovery waits for S-C2-B. No mechanism that Pekko lacks
- [x] Fifth RED in `scheduler_tests.rs` for the first case, beyond the four of `a4311a15`
- [x] GREEN written (Owner's authorization of 2026-12-14): L1, hand-over when `close()` was asked, no `stopped` when the
      publication lets something out, one guard per released task. RED assertions unchanged
- [ ] External GREEN certification

Limits: CA-4, CA-5 and P11 rest on the upstream source, not on a differential case. Only `SCH-TR-02` is compared;
`SCH-TR-01/03/04` and the replacement of the thread are S-C2-B. No inventory row changes.
