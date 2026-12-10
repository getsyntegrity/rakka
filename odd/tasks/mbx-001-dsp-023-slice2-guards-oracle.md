# AC-MBX-001 A4 / AC-DSP-023 A2 · slice 2: oracle differential for `MessageDispatcher.suspend/resume` guards (Owner, 2026-12-09)

Base: `f53eab40` (slice 1, PR #716). Source of truth: Pekko 2.0.0 `AbstractDispatcher.scala:316-332`, `Mailbox.scala:154-193`,
`FaultHandling.scala:62-64`. Owner decisions D2, D3, D4 apply (D1 not approved: MBX-DS-04, the rejection inside `resume`, stays out).
Limit: 400 changed lines. Agents run nothing deterministic: every result below comes from an external request and is checked off only
with its observed output.

Route (D3): a case in `MailboxOracle.java`, its line in `cases/oracle-only/mailbox.golden` written by the JVM (`check_mailbox_oracle.py
--record`, never by hand nor from Rust), and a crate-internal counterpart in `dispatcher_suspension_tests.rs` that compares byte for byte.
No public API: `Dispatcher::suspend/resume` stay `pub(crate)`, so the cases are `PENDING` in the harness, with the reason. Rust-Anything:
the PR gate's replay is `rust-anything app replay` and must stay at 0 divergences; these oracle-only cases are not recorded with
`app record` (D3).

## Cases
- MBX-DS-01 a foreign dispatcher neither suspends nor resumes the actor (`mbox.dispatcher eq this`).
- MBX-DS-02 nested suspensions through the dispatcher: only the last `resume` registers; an extra `resume` leaves the count at 0.
- MBX-DS-03 a stopped actor: `suspend`/`resume` leave it closed (Pekko: the dead-letter mailbox fails `mbox.actor eq actor`; Rakka: the
  cell's own `Closed`). Regression: `Closed` ignores both, so no guard mutant dies here.

## Steps
- [x] 1. Evidence RED (not behavioral RED: the behavior exists since slice 1): oracle cases, ids, `PENDING`, three counterparts, without
  golden lines. Expected: the oracle builds; the three counterparts fail with `the golden has the case`; the rest of the crate passes.
- [x] 2. GREEN: `check_mailbox_oracle.py --record` (external); the golden diff holds exactly three new lines; manifest rows; counterparts
  pass; `check_mailbox_oracle.py` (3 identical runs) passes. A difference between JVM and Rust is reported, never adjusted.
  Observed (external R-M8, archive `mbx-slice2-a23c9a9b…/R-M8-20261209`): RED 51a79435 exit 101, 906 passed + 3 `the golden has the case`;
  record +3/-0 (golden committed a23c9a9b); GREEN 909 passed, exit 0. `check_mailbox_oracle.py`: 113 cases x 3 runs, OK (archive `mbx-slice2-473248f8…/runs`, reconciled in MBX slice 4).
- [ ] 3. Independent read-only review; the reviewer picks the mutants (incremental, `scripts/mutate`) and checks the new tests kill them.
- [x] 4. PR gate (external): replay, coverage >= 95 % per crate, 300 s target, 600 operative, 900 maximum (gate + mutants <= 900).
- Reconciled in MBX slice 4 from `mbx-slice2-473248f8…`: PR gate APPROVED on 473248f8, 384 s (R-M9b); incremental mutants
  7/7 detected, 122 s; 473248f8 and the integrated 8591799a (#717) have the same tree. Step 3 stays open: the archived review
  (`REVIEW-REPORT.md`) is of 99891924, PASS WITH NON-BLOCKING FINDINGS, conditional; no report of the delta to 473248f8 is archived.
- Inventory unchanged here (D4: `partial` only after the evidence is certified and integrated, in slice 4).
- Outstanding, traced: `registers`/`unregisters` of A1 → AC-DSP-001 (D2); rejection inside `resume` → Q-DSP-9, not approved (D1).
