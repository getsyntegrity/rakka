# AC-MBX-001 / AC-DSP-023: acceptance evidence by clause (MBX slice 4, 2026-12-10)

Documentary consolidation of slices 1-3 (#716 = `f53eab40`, #717 = `8591799a`, #718 = `db115132`). Source of the clauses:
`docs/inventory/contracts/classic-dispatch.md` (AC-MBX-001 A1-A4, AC-DSP-023 A1-A2). Pekko 2.0.0 `9fbd2283`. Rust at `db115132`.
Evidence archive (outside the repository, read-only): `~/workspace/pablogore/rakka-evidence-archive/`, folders `mbx-slice1-*`,
`mbx-slice2-473248f8…`, `mbx-slice3-d2e49e87…` (`final-integration/SHA256SUMS`: 55/55 OK, 2026-12-10).

Result: both rows stay `partial`. Q-DSP-9 is open and A1's `registers`/`unregisters` belong to AC-DSP-001 (D2).

## Matrix

Unit tests: `src/dispatch/mailbox_status.rs` (`MailboxStatus`) and `src/actor/dispatcher_suspension_tests.rs` (real system, cell and
mailbox; the executor is the substituted boundary). Recorded cases are replayed by `rust-anything app replay`; MBX-DS-01..03 are
oracle-only, compared in-crate with `cases/oracle-only/mailbox.golden` (D3), and are `PENDING` in the harness because the API is `pub(crate)`.

| Contract | Clause | Pekko | Rust | Unit evidence | Differential evidence | Mutation evidence | Limitations | Status |
|---|---|---|---|---|---|---|---|---|
| MBX-001 | A1 suspended actor: received, not processed; resumed: processed; `suspensions=1`, `resumes=1` | `ActorModelSpec.scala:359-381` | `Dispatcher::suspend/resume` (`cell.rs`), `#[cfg(test)]` call log | `a_suspended_actor_processes_nothing_until_the_dispatcher_resumes_it`, `a_suspend_and_a_resume_sent_to_the_actor_go_through_its_dispatcher`, failure and stop-with-child variants | MBX-DS-02 (in-crate) | slice 1 F1/F2 RED→GREEN (archive `mbx-slice1-292c03bd…`) | `registers=1`, `unregisters=1` not ported (AC-DSP-001, D2); `msgsReceived` is not a counter (the log shows "not processed"); `run_until_idle` replaces the 1000 ms wait | partial |
| MBX-001 | A2 one turn at a time (Scheduled bit), no loss, per-sender order | `ActorModelSpec.scala:311-345`; `Mailbox.scala:216-277`; `Dispatcher.scala:80,146-171` | `register_for_execution`, `run_mailbox`, `process_mailbox`, `UnboundedMessageQueue` | none: `a_producer_that_fails_is_reported` and `every_unexpected_log_entry_changes_the_line` are harness self-tests, not A2 evidence | mb-0051 (MBX-CC-01b, default dispatcher): no loss and per-sender order within that scenario; mb-0050 (one thread) cannot observe A2 | X1 (D12): M1 5/5 direct on mb-0051 (`perSenderCounts=`); M4, M5, M6 5/5 direct each and M2 5/5 bounded-wait contract violation on mb-0050; M7 5/5 reused from R4 (D11) | exclusive turns are supported only indirectly, through the loss detector exercised by M1; Rust `maxInFlight` is 1 by construction (`with_actor`) and is not a direct proof of exclusivity; delayed duplicates after the lifecycle are out of scope (D8) | partial |
| MBX-001 | A3 state table, return values, Closed terminal, `canBeScheduledForExecution` | `Mailbox.scala:47-55,134-237,255-260` | `MailboxStatus` | 15 tests in `mailbox_status.rs`, including three concurrent ones | mb-0001..mb-0008 (MBX-ST-01..08) | none chosen | suspension counter overflow, unresolved finding: Rust adds `SUSPEND_UNIT` to a `u32` (the 2^30-th nested suspension overflows; unchecked `+`: panics in debug, wraps in release); Pekko adds `suspendUnit` to a signed `Int` that packs the status in bits 0-1 (overflows at the 2^29-th); the contract proposed panic in debug / saturation in release, which is not implemented; no overflow test; reachability not shown | partial |
| MBX-001 | A4 dispatcher guards and re-registration | `AbstractDispatcher.scala:316-332` | see AC-DSP-023 | see AC-DSP-023 | see AC-DSP-023 | see AC-DSP-023 | rejection inside `resume`: Q-DSP-9 | partial |
| DSP-023 | A1 suspend/resume through the dispatcher | `AbstractDispatcher.scala:316-332`; `FaultHandling.scala:62-64` | `Dispatcher::suspend/resume`; the cell's four calls go through them | as MBX-001 A1 | MBX-DS-02 | slice 1 F1 | as MBX-001 A1 | partial |
| DSP-023 | A2 `mbox.dispatcher eq this` | `AbstractDispatcher.scala:321,330` | `cell.runs_on(self)` | `a_dispatcher_does_not_suspend_or_resume_an_actor_that_runs_on_another` | MBX-DS-01 | slice 1 review N1 (an earlier foreign-executor assertion could not fail) | none beyond Q-DSP-9 | supported |
| DSP-023 | A2 `mbox.actor eq actor` | `AbstractDispatcher.scala:321,330` | no explicit guard: the cell owns its status; a stopped actor is `Closed` | `a_stopped_actor_stays_closed_and_is_never_registered_again` | MBX-DS-03 | none: Rakka has no such guard to mutate | MBX-DS-03 is a regression check, not a detector of a missing closed-mailbox guard; same observable result, different mechanism | supported (outcome only) |
| DSP-023 | A2 `resume` registers only when the count reaches 0; an extra `resume` keeps 0 | `AbstractDispatcher.scala:329-331`; `Mailbox.scala:154-173` | `status.resume()` then `register_for_execution` | `resume_registers_the_mailbox_only_when_the_last_suspension_is_lifted` (observes `executor.submissions` directly) | MBX-DS-02: processing outcome only (`suspendCount`, `queued`, `log`), no registrations | none chosen | registrations are observed only in the unit test (executor substituted) | supported |
| DSP-023 | `registerForExecution` rejected inside `resume` | `Dispatcher.scala:146-171`; `ActorCell.scala:490-580` | `let _ = cell.register_for_execution(..)`; the `Error` is published | none | none (MBX-DS-04 not approved, D1) | none | held unobservable today by the slice 1 review (every caller runs inside a `Scheduled` turn); not shown unreachable | blocked by Q-DSP-9 |

## Mapping checked

| Case | Oracle | Golden | Rust | Recording | `cases/coverage.tsv` | Inventory |
|---|---|---|---|---|---|---|
| MBX-DS-01..03 | `MailboxOracle.java:1998-2029` | `mailbox.golden:112-114` | `dispatcher_suspension_tests.rs:266-327` | none (D3) | not a recorded case | AC-MBX-001, AC-DSP-023 notes |
| MBX-CC-01 | `MailboxOracle.java:1365` (`producersRace`, one thread) | `mailbox.golden:56` | `mailbox_cases.rs` | `rust/app-cases/mb-0050.*` | `none`: observes AC-MBX-002 / AC-CELL-003 (manifest), rows outside this slice | not cited |
| MBX-CC-01b | `MailboxOracle.java:1367-1368` | `mailbox.golden:57` | `mailbox_cases.rs` | `rust/app-cases/mb-0051.*` | `AC-MBX-001`, `cited` | AC-MBX-001 notes |

Golden lines and recordings were not changed. The manifest row of MBX-CC-01b now also cites AC-MBX-001.

## Slice 3 certification (`d2e49e87`, integrated as `db115132`, same tree `985f409d`)

PR gate APPROVED 9/9, 522 s (`python3.12 tools/gates/gates.py pr --no-reuse`). `rakka-actor` coverage: lines 98.21 %, functions
97.45 %, regions 98.04 % (this crate, not the workspace). Replay 3830/3830 applicable, 8 approved differences, 1 not applicable,
0 unauthorized divergences. Stability 40/40 (mb-0050 and mb-0051, 20 runs each). JVM oracle 114 cases × 3 runs. `app record` again:
byte-identical recordings (R5). Mutation campaign X1 (5 mutants × 5): 25/25 valid detections under D12 (20 direct behavioral, 5 bounded-wait
contract violations by M2, 0 generic crashes, 0 survivors), 732 s, record self-hash
`8264c386b8165a18f3708884004f39259981b090ad11bd1d30311372f5b599eb`; with M7 5/5 reused from R4 (D11): 6 distinct mutants,
30/30 valid detections (25 direct behavioral, 5 bounded-wait). Gate + campaign 1254 s, above the ordinary 900 s: extraordinary authorization `D13-mbx-slice3-d2e49e87936a`,
this SHA only, mutation only; the ordinary policy and budget did not change. M3 excluded as redundant with M2 for this scenario only
(D10), not as universally equivalent. Independent review: GO. Details: `final-integration/` and `X1-AUTHORIZATION.md` in the archive.

Kept limitations: Rust-Anything was not rerun while the final campaign was prepared; the historical R3 defects stay as recorded
(the M7 stderr probe prints before `with_actor`; R3's verdict missed `u-fmt` exit 1).

## Unresolved finding

Suspension counter overflow (A3): implemented arithmetic differs from Pekko's and from the contract's proposal, untested, reachability
not shown. No decision is recorded; it awaits the Owner.

## Debt, not changed here

The harness `PENDING` reason of MBX-OR-01, OR-02, OR-04, CL-01, CC-02 and CC-04 ("needs the user queue and the dispatcher on the
actor cell") is stale: MBX-CC-01/01b already run real producers through the cell's queue and dispatcher. What they still need is a `HookQueue` injected into a real cell
(manifest instrument "real actors + HookQueue"; MBX-CC-05a says "the cell does not accept a hook queue yet"). They remain unproduced
by Rakka and are not evidence here. Only MBX-CL-01 cites AC-MBX-001. Updating the reason touches `crates/` and is another slice.
