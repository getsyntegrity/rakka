# S-C1.0 — differential evidence for `close()` (AC-SCH-009; Q-SCH-10 (a))

Base `267b7015` (tree `76f86016`), Pekko 2.0.0 `9fbd2283`, branch `slice/sch-009-s-c1-0-differential-evidence`, worktree
`rakka-wt-sch009-c1-0`. Slice of evidence only: oracle cases and their external stage A. No Rust, no `termination.rs`, no
`scheduler.rs`, no golden until the Owner's external results exist. Budget 400 lines. Closes no contract row.

Partition approved by the Owner: S-C1.0 evidence → S-C1.1 classification during `close()` → S-C1t `whenTerminated` failure
(owner row AC-SYS-005, set to `partial` in its documentary slice, next free `Q-SYS-n` checked for collisions, original cause kept,
public API untouched; the inner `Boxed Exception` only if the contract verifies it, never Java's outer `get()` wrapper) → S-C2
timer recovery → S-C3 closes AC-SCH-009. `owner-decisions.tsv` is the Owner's.

## Carried over (not redone)

- `SCH-RC-01` / `SCH-RC-02` and the stderr diagnostics, from `8a9dc0e3`. Their stage A results (`evidence-stage-a-20261211T185931Z`:
  RC-01 `reports=0`, RC-02 `afterInterrupt=0` and a failed `whenTerminated`) stay untouched as history.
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

## Status

- [x] Base `267b7015` verified; worktree and branch created from `origin/feat/pekko-rust-pilot-migration`.
- [x] Oracle cases written. Nothing compiled or run (not authorised): the Java is unchecked until stage A builds it.
- [ ] Stage A results; golden lines (S-C1.1); gate and independent review (certification of S-C1.0).
