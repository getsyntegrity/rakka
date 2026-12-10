# AC-MBX-001 / AC-DSP-023 · MBX slice 4: documentary consolidation (Owner, 2026-12-10)

Base: `db115132` (slice 3, PR #718), tree `985f409d`. Upstream: Pekko 2.0.0 `9fbd2283`. Documentation only, plus one doc comment in
`dispatcher_suspension_tests.rs` (N2) and one citation in a doc comment of `cell.rs`; no production code, behavioral test,
oracle, golden, recording, approved difference or tooling change. Limit: 400 changed lines. Decisions preserved: D1 (Q-DSP-9 stays
unresolved), D2 (`registers`/`unregisters`/inhabitants belong to AC-DSP-001), D10 (M3 redundant with M2 for this scenario only), D11 (M7
reuse from R4), D13 (extraordinary authorization, this SHA only). Agents run nothing deterministic: generators, checks and gates are
external, and a step is checked off only with its observed output.

## Steps
- [x] 1. Clause matrix from the contracts and the archive: `docs/evidence/slices/mbx-001-dsp-023-acceptance.md`.
- [x] 2. Inventory: AC-MBX-001 and AC-DSP-023 `pending` → `partial` (impl and validation); dated note with `Q: Q-DSP-9`; the stale
  "comparado con casos 2.0.0" segment rewritten in `apply_comparison.py`'s format (Q-MBX-5 and Q-X-4 are accepted, no longer open).
- [x] 3. Q-DSP-9 registered as `proposed`, without a recommendation, in `classic-dispatch.decisions.tsv` and `owner-batch-02.md`, and
  declared in both contracts. Meaning unchanged: unresolved, not authorized, not declared unreachable.
- [x] 4. Coverage: `mb-0051` → `AC-MBX-001 cited`; manifest row of MBX-CC-01b also cites AC-MBX-001. `mb-0050` stays `none`: one
  thread cannot observe A2; it observes AC-MBX-002 / AC-CELL-003, rows outside this slice.
- [x] 5. ODD of slices 1-3: steps checked off only where the archive holds the observed result; the three review steps stay open
  (no archived report of the final candidate).
- [x] 6. Generated files (external): `generate.py` and `unit_plan.py` exit 0, then `check.py` exit 0 (`failures=0`); evidence
  `rakka-pending-2026-12-10/mbx4/evidence-r2-generate-20261210T153005Z`.
- [ ] 7. External validation on the candidate SHA (script outside the repository): `check.py`, `unit_plan.py --check`, package
  tests, coverage reconciliation, the PR gate runner.
- [ ] 8. Independent read-only review.

## Outcome proposed
- AC-MBX-001: PARTIAL. Partial: A4 (dispatcher guard and re-registration at zero supported; actor guard by outcome only; rejection inside
  `resume` blocked by Q-DSP-9), A2 (no loss and per-sender order in mb-0051;
  exclusive turns only indirectly, through M1's loss detector), A3 (overflow unresolved). Missing: A1 `registers`/`unregisters`
  (AC-DSP-001) and Q-DSP-9.
- AC-DSP-023: PARTIAL. Supported: A1 suspensions/resumes, the dispatcher guard, re-registration only at zero (registrations observed in the unit test only;
  MBX-DS-02 shows the processing outcome); the actor guard by
  outcome only (MBX-DS-03 is a regression check). Blocked: the rejection inside `resume` (Q-DSP-9).

## Debt, traced
- MBX-OR-01/02/04, CL-01, CC-02, CC-04: the harness `PENDING` reason is stale; the real blocker is a `HookQueue` in a real cell.
  Fixing the reason touches `crates/`: another slice.
- Unresolved finding: suspension counter overflow (`u32` in Rust, packed signed `Int` in Pekko; the contract's proposed saturation is
  not implemented; no test; reachability not shown). No decision recorded; awaits the Owner.
