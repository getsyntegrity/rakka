# AC-MBX-001 + AC-DSP-023: `MessageDispatcher.suspend/resume` with its identity guards (Owner, 2026-12-09)

Goal: close AC-MBX-001 and AC-DSP-023 at 100 %, in dependent atomic slices of at most 400 lines (no size exception). Decisions already
accepted and respected: Q-MBX-5, Q-MBX-6, Q-X-4. No new dependency, no change to the factory. Source of truth: Pekko 2.0.0
`AbstractDispatcher.scala:316-332`, `Mailbox.scala:121-228`, `ActorModelSpec.scala:311-329,359-381`.

Agents run nothing deterministic (Owner policy 2026-12-08): every RED, GREEN, replay, coverage and mutant result below comes from an
external request in `rakka-pending-2026-12-09/REQUESTS.md` and is checked off only with its observed output.

## Slice 1 (this one): the dispatcher API and A1

- [x] 1. RED: `dispatcher_suspension_tests.rs` (4 integration tests: A1, nested resume, dispatcher guard, closed mailbox) without `Dispatcher::suspend/resume` (expected: compile error E0599 on `suspend`/`resume`)
- [x] 2. GREEN: `Dispatcher::suspend(&ActorCell)` / `resume(&Arc<ActorCell>)` in `cell.rs`; the four `status.suspend()/resume()` calls of the cell (`suspendNonRecursive`/`resumeNonRecursive`) go through them
- [x] 3. Replay, coverage >= 95 % per crate, PR gate (external), incremental mutants (9/9 detected, archive)
- [ ] 3a. Provenance: the incremental mutants were chosen by the reviewer (not archived)
- [ ] 4. Independent read-only review

Observed externally on 08a91aeb (`rakka-evidence-archive/mbx-slice1-08a91aeb792c8e1f9377966dc4aad9dba134c4d8`): RED on abfab117 valid
(exit 101, 11 × E0599). GREEN 3 passed / 1 failed, crate 901 passed / 1 failed, clippy PASS, fmt FAIL (`dispatcher_suspension_tests.rs:118`).
The failure, `a_stopped_actor_stays_closed_and_is_never_registered_again` at `is_closed()` (line 131), came before any `suspend`/`resume`:
the fixture used `system.stop`, which sends `StopChild` to the user guardian (Pekko `ActorSystem.scala:970-978`, same in the port), and the
guardian runs on the internal dispatcher's threads, so `run_until_idle` could return before the `Terminate` reached `w`. Fixture error, not
production: c37886e3 calls `actor.stop()` (the same `Terminate` the guardian ends with) and fixes the fmt line. Both need a new RED (fixed
test on abfab117's production) and GREEN/regression.

Known gap, not decided here: Pekko lets the rejection of `registerForExecution` inside `resume` unwind into `handleInvokeFailure`; the port
keeps what `run_mailbox` already does with the same call (`let _ =`; the `Error` is published). To be proposed as a Q before DSP-023 is `done`.
The reviewer holds it unobservable today, with these preconditions (checked on 6e37cf7a): every caller of `resume_after_failure`
(`fault_resume`, `finish_create`, `finish_recreate`) runs inside `system_invoke`, so the mailbox is `Scheduled`, `set_as_scheduled` fails and
nothing is submitted or rejected; the only effect left is asking `has_messages` (F2). A new caller outside a turn voids the argument. Not a
divergence and not a closed Q.

### Independent review of 1fe2ea5e: REQUEST CHANGES (F1, F2, N1, N2)

- [x] F1 RED 36d44e97: `Dispatcher.calls` (`#[cfg(test)]`, Pekko's interceptor counters) without increments; 3 integration tests through the
  actor fail on `suspensions`/`resumes` (A1 via `Suspend`/`Resume`, a failure, a stop with a child). Expected: compiles, 3 failed
- [x] F1 GREEN 23cf552e: `Dispatcher::suspend/resume` record their calls. Expected: all `dispatcher_suspension` tests pass
- [x] F2 RED 9899c862: a queue whose `has_messages` panics while `resume_after_failure(true)` registers. Expected: only the `clearFailed ran`
  assertion fails (the panic already reaches the caller with its own payload)
- [x] F2 GREEN ee198470: `catch_unwind` around `dispatcher.resume`, `clear_failed` (a poisoned lock does not replace the panic), `resume_unwind`
- [x] N1/N2 6e37cf7a: the foreign executor assertion could not fail (registration always uses the cell's own dispatcher); the closed-mailbox
  test is a regression only
- [ ] Mutants (one per call of the cell, independent): `rakka-pending-2026-12-09/plan-mbx1-f1/plan`, run only if the reviewer chooses them
- Not ported, pending the Owner: `registers`/`unregisters` (`AbstractDispatcher.scala:269-284`, `register`/`unregister` with `inhabitants`).
  The port has no such methods on `Dispatcher`: `ActorCell::start` (`cell.rs:474`) is `attach` and `ActorCell::detach_mailbox`
  (`cell.rs:1659`) is the mailbox half of `unregister`; there is no inhabitants count. Porting the counters needs a production API.

Reconciled in MBX slice 4 (2026-12-10) from the archive only: RED abfab117 exit 101 (`mbx-slice1-08a91aeb…/red`) and the fixed-test RED
on abfab117 exit 101, GREEN 1fe2ea5e exit 0 with crate, clippy and fmt 0 (`mbx-slice1-1fe2ea5e…`); F1/F2 RED 101 and GREEN 0 on the SHAs
above, `final` 0 on 292c03bd, which contains 6e37cf7a (`mbx-slice1-292c03bd…`); PR gate APPROVED on 0867a017, 388 s, and incremental
mutants 9/9 detected (`mbx-slice1-0867a017…`; the archive does not show that its plan is `plan-mbx1-f1`, so that item stays open); 0867a017 and the integrated f53eab40 (#716) have the same tree. Step 4 stays open: no
review report is archived for slice 1.

## Slice 2 (depends on 1): oracle differential for A3/A4

- [x] Oracle commands (JDK 17, Pekko 2.0.0) that call `dispatcher.suspend/resume` on a cell of the same and of another dispatcher and on a stopped actor: MBX-DS-01..03, compared in-crate with `cases/oracle-only/mailbox.golden` (D3; see `mbx-001-dsp-023-slice2-guards-oracle.md`)
- [ ] Recorded with `rust-anything app record` and replayed from `mailbox_cases.rs`: not done; D3 replaced it with the in-crate comparison
- [x] Inventory: `impl`/`validation` of AC-MBX-001 and AC-DSP-023, contract notes, regenerated package (external): MBX slice 4, `odd/tasks/mbx-documentary-consolidation.md`; both rows `partial`
