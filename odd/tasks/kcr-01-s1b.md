# KCR-01-S1b — the report of a drop never causes another (OQ-R-04)

Base `263c5df1` (KCR-01-S1), Pekko `9fbd2283`, branch `slice/kcr-01-s1`. Ratified by the Owner on 2026-12-22; text and evidence in
`rakka-pending-2026-12-19/KCR-01-S1b/` (`ratification.md`). Proposed register id: Q-EVT-14 (the register is not edited here).
Budget: 400 manual lines. Every deterministic run is external; each case that can abort runs in its own process.

Rule: while a thread reports a message dropped after `unstarted-push-timeout`, a diagnostic event (`WarningEvent`, `DeadLetter`,
`SuppressedDeadLetter`) it delivers to a reference in hand-over that also times out is dropped for that reference and not reported.
Guard per thread, restored also on panic. No new wait, queue, dependency or public API.

Accepted divergence: Pekko reports every level until the hand-over ends or the stack does.
Accepted limit: a diagnostic published synchronously by a user mailbox inside that context is not reported when dropped.
Out: full bounded mailbox, recursion made by user code, S2, user `Drop` under a lock, AC-EVT-007. MBX-PT-01..06 unchanged.

- [x] RED observed externally on `263c5df1`: 16 expected failures, 12 kept (`red-20261223T013733Z`)
- [x] GREEN observed externally: 28 cases, workspace, clippy, format (`green-20261223T014202Z`)
- [x] Mutations detected: without the type check, the context check, the restore (same run); restoring `false` (`nested-20261223T014625Z`)
- [ ] R1 probes and PR gate on the final SHA, and independent review of S1 and S1b together: recorded in the evidence directory and
      in #774, because a change here would give another SHA. This slice closes the OQ-R-04 risk that `kcr-01-s1.md` lists as open.
