# S-C1.0 — differential evidence for `close()` (AC-SCH-009; Q-SCH-10 (a))

Base `267b7015` (tree `76f86016`), Pekko 2.0.0 `9fbd2283`, branch `slice/sch-009-s-c1-0-differential-evidence`, worktree
`rakka-wt-sch009-c1-0`. Slice of evidence only: oracle cases and their external stage A. No production Rust (`termination.rs`, `scheduler.rs`
untouched); the only Rust change is in the parity harness, see "Rust change in the harness". Golden only after the Owner's external results. Budget 400 lines. Closes no contract row.

Partition approved by the Owner: S-C1.0 evidence → S-C1.1 classification during `close()` → S-C1t `whenTerminated` failure
(owner row AC-SYS-005, set to `partial` in its documentary slice, next free `Q-SYS-n` checked for collisions, original cause kept,
public API untouched; the inner `Boxed Exception` only if the contract verifies it, never Java's outer `get()` wrapper) → S-C2
timer recovery → S-C3 closes AC-SCH-009. `owner-decisions.tsv` is the Owner's.

## Carried over (not redone)

- `SCH-RC-01` / `SCH-RC-02` and the stderr diagnostics, from `8a9dc0e3`. Their stage A results (`evidence-stage-a-20261211T185931Z`:
  RC-01 `reports=0`, RC-02 `afterInterrupt=0` and a failed `whenTerminated`) stay untouched as history, but see "Final correction round".
- Not carried: the Rust tests (`scheduler_tests.rs`) and the old ODD; both belong to S-C1.1.

## `SCH-RC-03` (new)

A scheduler built directly over a live `ActorSystem` (`loglevel = ERROR`), four run-on-close tasks A..D (B throws
`IllegalStateException("boom", RuntimeException("root"))`, C a `SchedulerException`), an ordinary task E, then `scheduler.close()`.
Expected by the source (`LightArrayRevolverScheduler.scala:188-197`): `ran=[A, B, C, D] ordinaryRan=false errors=1
forSchedulerException=0`, with message `exception while executing timer task` and the original class, message and cause instance.

Observer: an actor subscribed to `Logging.Error`; each event counts down the latch of its `logSource`. Two independent, bounded (10 s) syncs:

- **A, subscription before `close()`**: `subscribe` returns true, then a probe error from source `SCH-RC-03-probe` is published and
  awaited, before any task is scheduled. Proves the path bus → observer works, not only that registration was called.
- **B, events processed before the result**: `log.error` publishes synchronously on the caller (`BusLogging.notifyError` →
  `bus.publish` → `subscriber ! event`), and `close()` runs the tasks on the calling thread (`runTask` inside
  `Await.result(stop()).foreach`). A sentinel error published afterwards by that same thread is enqueued behind them: one
  producer, one FIFO mailbox, one consumer. The observer having seen the sentinel implies it processed every earlier event. A
  momentarily empty list proves nothing; only the sentinel does. No sleeps. If the sentinel does not arrive the case ends in `ERR`.

## Stage A (external, outside any LLM session)

Three runs per case for `SCH-RC-01/02/03` on the exact candidate (SHA/tree/base checked, JDK 17, clean new checkout), identical
output required, `ERR` rejected, SHA256SUMS over the evidence. RC-03 not matching the prediction above is a stop for the Owner.
Scripts and checksums: `rakka-pending-2026-12-11/sch009-c1-0/`.

## Stage A result (external, Owner, 2026-12-11)

PASS, exit 0, 9/9 runs, three identical results per case. Evidence `rakka-pending-2026-12-11/sch009-c1-0/evidence-stage-a-20261211T191711Z/`
(`SHA256SUMS` all OK, rechecked at closure). Executed candidate: SHA `a1deb6bede24fb5fabaffb6c22b7ca6e0b9ec12a`, tree
`297b7e077262a5f3ad35a9ad97be5f5133af5858`, base `267b7015974291fb4ebe250749cddfe20710b18f`, JDK 17.0.21, Maven 3.10.1, Darwin arm64.
The Owner accepted the evidence to continue.

- **SCH-RC-03** matches the source prediction: `ran=[A, B, C, D] ordinaryRan=false errors=1 forSchedulerException=0
  source=SCH-RC-03 message=exception while executing timer task cause=java.lang.IllegalStateException: boom
  causeOfCause=java.lang.RuntimeException: root sameInstance=true`. It is the direct evidence that a non-fatal failure of a run-on-close
  task is published as `Logging.Error` with its original cause on a scheduler over a live `ActorSystem`.
- **SCH-RC-01 / SCH-RC-02** are byte-identical to the history of `8a9dc0e3` (`evidence-stage-a-20261211T185931Z`).
- **RC-01 `reports=0`: empirical observation only.** The stage A runs of RC-01 printed `reports=0` and an empty stdout. The cause is
  NOT established and, by Owner order, is not investigated here. Nothing may be inferred from it about publication during termination;
  RC-03 is the only evidence of publication, on a live system.
- **Obligation found through RC-02**: after an `InterruptedException` of a run-on-close task Pekko's `whenTerminated` FAILED in the
  observed run; the chain printed was `ExecutionException[java.util.concurrent.ExecutionException: Boxed Exception] <-
  ExecutionException[Boxed Exception] <- InterruptedException[stop]`. Which links of that chain belong to the contract and which come
  from how the oracle reads the future is not demonstrated; S-C1t decides it from the source. Rakka's `termination.rs` reports the
  error of `close()` and completes Ok. That obligation belongs to S-C1t (owner row AC-SYS-005), not to S-C1.1.
- Golden: the three lines of `golden-candidate.txt` appended verbatim to `cases/oracle-only/scheduler.golden`; the three ids added to
  `cases/oracle-ids/scheduler.txt` in the oracle's own order (equal to the oracle's `ids-all.txt`).
- Java not modified since the executed candidate: `oracle/` is byte-identical to `a1deb6be`. No production Rust, no Rust tests.

## Rust change in the harness (`56267480`)

`crates/rakka-actor/examples/classic-parity/scheduler_cases.rs` (+15, example harness, not production): `SCH-RC-01/02/03` are added to
`scheduler_cases::PENDING` with the reason `RUN_ON_CLOSE`. Reason: `recorded_scheduler_cases_match_pekko` requires every id of
`cases/oracle-ids/scheduler.txt` to be recorded or listed in `PENDING`, and the three ids are oracle-only until S-C1.1 compares them.
PENDING treatment: the same list and the same test already carry `SCH-ST-*`; the check `recorded + unproduced == oracle ids` stays strict
(a stale entry fails it), no recorded case is removed or relaxed, and the three entries leave the list with S-C1.1. No
`cases/*.jsonl`, `rust/app-cases` or `tools/` change. No new divergence, no D1/D2 answer.

External PR gate for `56267480` (tree `8b97b988`): APPROVED, exit 0, 579 s (target 300 s exceeded, within the 600 s operative budget),
9/9 gates PASS, replay 3830/3830 applicable + 1 not applicable + 8 approved differences (diverge 0), coverage 98.04 % lines. Evidence:
`tools/certify/gate-runs/56267480c827/20261211-163824/`. Valid only for that SHA; this ODD edit makes a new candidate.
- Next: S-C1.1 (classification during `close()`, with the Rust tests of `8a9dc0e3`) and S-C1t (`whenTerminated` failure).

## Final correction round (Owner GO, on `c6c53bd6`; unpublished)

Independent review accepted; one consolidated round. No production code, no certification infrastructure, no divergence, no D1/D2.
- **RC-01 id renamed** (the golden holds `reports=0`, so the id must not say a failure was reported): now `... neither a non-fatal
  failure nor a SchedulerException stops it, and an ordinary task is not run`. Changed in the oracle, `cases/oracle-ids/scheduler.txt` and
  `PENDING`. The old golden line is stale until stage A regenerates it (not edited by hand).
- **RC-02 false positive removed.** `afterInterrupt=0` was also what an interrupter that happened to run last would print, and Pekko does
  not order the tasks (`stop()` returns an unordered collection). Now all three tasks throw the `InterruptedException`; whichever runs
  first ends `close()`. Outcome `ranOfTasks=1/3` proves, whatever the order, that two tasks were pending after the interrupting one
  and did not run. Id renamed accordingly (oracle, ids, `PENDING`). No order is assumed. If stage A prints anything but `1/3`, that is
  a stop for the Owner.
- **`System.setOut` is restored** in `closeObserved` even if `close()` or the 10 s `get` fails (nested `finally`); `closeClassifies`
  already restored it in its `finally`.
- **ODD**: the unproven claims about `reports=0` and about Java's `ExecutionException` being an artifact are removed (see above).

Limitations: RC-01 cause of `reports=0` unknown; the `whenTerminated` chain contract is unverified (S-C1t); the gate PASS of `56267480`
is not transferred to this candidate; RC-01/02 golden lines and the stage A of the corrected oracle are pending (external). AC-SCH-009
stays open.

## Stage A result of the corrected candidate (external, Owner, 2026-12-11)

PASS, 9/9 runs, three identical results per case (3 distinct sha256 over 9 files, no `ERR`), 5 s. Evidence
`rakka-pending-2026-12-11/sch009-c1-0/evidence-stage-a-20261211T201657Z/` (`SHA256SUMS` all OK). Executed candidate: SHA
`82bc4a2b739a5fc16252c5b644454a1d3c73e272`, tree `f4b88563f03b6e9b89158f61376168b789240427`, base `267b7015974291fb4ebe250749cddfe20710b18f`,
Pekko `9fbd2283`, JDK 17.0.21, Maven 3.10.1, Darwin arm64. Owner-authorised extra checks (RC-02 `ranOfTasks=1/3` in the three runs with the
tasks registered before `close()` in the oracle source; RC-03 equal to the previous evidence) passed.
- RC-02: `ranOfTasks=1/3 reports=0 terminated=failed <- ...InterruptedException[stop]`. RC-03 unchanged and as predicted.
- RC-01: `reports=0`, an observation with no causal attribution (not investigated, by Owner order).
- Golden regenerated only from `golden-candidate.txt`: RC-01 and RC-02 lines replaced, RC-03 unchanged; ids equal the oracle's `ids-all.txt`
  and `PENDING`. `oracle/` tree `200c9044` is identical to the executed one. Production, certification infrastructure, D1/D2 untouched.
- Rust-Anything: no new recorded case is produced here (oracle-only until S-C1.1); no `cases/*.jsonl` or `rust/app-cases` change.

## Status

- [x] Base `267b7015` verified; worktree and branch created from `origin/feat/pekko-rust-pilot-migration`.
- [x] Oracle cases written, built and run externally (stage A 9/9, identical, RC-03 as predicted).
- [x] Golden lines and ids recorded; evidence checksums verified; identity (SHA, tree, base) verified.
- [x] Gate APPROVED for `56267480` (see above); the ODD correction is a new SHA that needs its own review/certification.
- [x] Stage A of the corrected RC-01/RC-02 and regenerated golden (see "Stage A result of the corrected candidate").
- [ ] External PR gate and independent review of the final candidate (no RED/GREEN of production, no production mutant campaign:
  this slice is differential evidence only; no new exception).

## Methodological exception (Owner, 2026-12-12)

PR #727 (candidate `e7d64478`, merge `6c7f2f6b`) stays integrated, as the retrospective review recommends. Exception on
record: that review was not done in a new session, and no earlier review of the final SHA was found. The gate is not rerun.
