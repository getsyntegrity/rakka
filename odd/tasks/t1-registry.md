# T1 registry — D-REG phase 1 (`chore/t1-registry`)

Base `6c7f2f6bf1fd110b6e3b86232c3891850464293e` (origin/feat/pekko-rust-pilot-migration after #727, S-C1-0 integrated), Pekko `9fbd2283`
(2.0.0, read-only), worktree `rakka-wt-t1-registry`. Documentary slice: no production code, no new tests, nothing is ratified.
Not touched: `docs/decisions/owner-decisions.tsv`, the text of existing Q, `impl`/`validation`, Typed, `tools/*`, `scripts/*`.
Every deterministic run (generate.py, check.py, unit tests) is external; generated files are committed only with that output.

Pekko First classification: all edits are P0 (record or correct metadata; no behaviour changes). The seven Q are `proposed`.

## Tasks

- [x] Ids Q-SCH-13, Q-SCH-14, Q-DSP-12, Q-CELL-16, Q-UTIL-33, Q-EVT-12, Q-CFG-43 free in the base (`git grep -w` over `docs/` found none)
- [x] One row per id in the group `*.decisions.tsv` (`status=proposed`, 2.0.0 `path:line` evidence) and one entry each in `docs/owner-batch-02.md`.
  Q-CFG-43 goes to `classic-foundation` (where Q-CFG-14 lives). NEW-CON-2, Q-SUP-16 and E-14/Q-CFG-14 are not registered or touched
- [x] `affected_rows`: Q-EVT-2 + AC-EVT-020, Q-EVT-9 + AC-REF-015, Q-CELL-4 + AC-SYS-019 (rows exist in `actor-classic.tsv`)
- [x] 24 `VERIFIED_DROP` rows checked one by one against `upstream/pekko` (rule: drop only when neither the contract text nor the cited 2.0.0
  lines of the row use the dependency's subject). 8 rows verified and edited, 16 rejected (kept as they were); evidence in HANDOFF.md
- [x] AC-SCH-009 keeps `depends_on = AC-DSP-001` (depends on Q-SCH-13, ratified after this commit)
- [x] H-INV-1: evidence of AC-DSP-017.1 and AC-JAPI-004.3 reanchored to 2.0.0
- [x] External (Owner-reported, not run in this session): unit_plan 77 units 0 problems, check.py PASS, 156/156 tests PASS, 297 lines changed, 11 historical exceptions, none new
- [ ] Draft PR, independent review (GO), `ratify-t1.sh` by the Owner, gate on the final SHA, merge: not started

Chronology deviation: this file was written after the edits of the registry rows, not before; ODD-before-change is not met.
