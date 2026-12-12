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
- [x] `affected_rows`: Q-EVT-2 + AC-EVT-020, Q-EVT-9 + AC-REF-015, Q-CELL-4 + AC-SYS-019 [AC-SYS-019 reverted in round 2] (rows exist in `actor-classic.tsv`)
- [x] 24 `VERIFIED_DROP` rows checked one by one against `upstream/pekko` (rule: drop only when neither the contract text nor the cited 2.0.0
  lines of the row use the dependency's subject). 8 rows verified and edited, 16 rejected (kept as they were); evidence in HANDOFF.md
- [x] AC-SCH-009 keeps `depends_on = AC-DSP-001` (depends on Q-SCH-13, ratified after this commit)
- [x] H-INV-1: evidence of AC-DSP-017.1 and AC-JAPI-004.3 reanchored to 2.0.0
- [x] External (Owner-reported, not run in this session): unit_plan 77 units 0 problems, check.py PASS, 156/156 tests PASS, 297 lines changed, 11 historical exceptions, none new
- [x] Draft PR #728 at 4ca204d2 (self-review: CHANGES REQUIRED)
- [ ] Independent review (GO), `ratify-t1.sh` by the Owner, gate on the final SHA, merge: not started

Chronology deviation: this file was written after the edits of the registry rows, not before; ODD-before-change is not met.

## Round 2 — corrections to the self-review of 4ca204d2 (written BEFORE editing; documentary only)

Pekko First: P0 (record, correct or narrow metadata). Seven Q stay `proposed`; no new Q; no Rust, tools, owner-decisions.tsv or consistency-baseline.tsv.
Constraint: <= 400 lines accumulated vs base, including the later regeneration. Rust-Anything `map` (read-only) is used to contrast contracts with Rust.

- [x] 1 Q-EVT-12: split subscriber/classifier null (IAE) from the functional mode `sys == null`; document upstream; leave the sys clause for the Owner
- [x] 2 Q-CFG-43: drop wrong cites; anchor ActorSystem.scala:280; Pekko vs Typesafe Config; mark missing evidence pending
- [x] 3 Q-CELL-4: revert only AC-SYS-019 from affected_rows
- [x] 4 AC-CFG-017.2/.4/.5: restore depends_on AC-CFG-001 (5 removals and 16 kept stay)
- [x] 5 H-INV-1: keep reanchors; document removal in 2.0.0; no state/contract/visibility change
- [x] 6 Q-SCH-14: both clearAll branches and exact location of log.info, thread.start, log.error
- [x] 7 Q-UTIL-33: cite VirtualThreadSupport.scala:81; keep Q-X-4 scope
- [x] 8 Q-CELL-16: E-19 located in campaign-b/consolidation (outside the repo); recorded as not verifiable from the repository
- [ ] External validation after the edits (Owner): generate.py, unit_plan.py, check.py, tests

Round 2 notes: Rust-Anything `map` returned no registered ports for this repo (ports: []), so contracts were contrasted with Rust by reading the crate (event/mod.rs:149, system_from_config.rs:140). Edits are by hand; generated files touched only to revert Q-CELL-4/AC-SYS-019 and must be regenerated externally.

## Round 3 — corrections to the independent review of round 2 (written BEFORE editing; documentary only)

Worktree identity checked before editing: `rakka-wt-t1-registry`, branch `chore/t1-registry`, HEAD 4ca204d2, merge-base with the base 6c7f2f6b.
Pekko First: P0 (record, restore or narrow metadata). Owner authorization: accepts the eight findings and authorizes only the corrections below.
Seven Q stay `proposed`; nothing is ratified; no Rust, tools, scripts, owner-decisions.tsv, consistency-baseline.tsv or contract states touched.
Generators, tests and gates are not run in the session; generated files are not edited by hand beyond what is listed; the cumulative limit (400 lines, regenerated files included) is measured by the Owner after regeneration.

- [x] F1 Restore `depends_on` (and drop the round-1 note) of AC-CELL-018 (AC-DSP-016), AC-SUP-005 (AC-SUP-006.1), AC-CELL-002.1 (AC-SUP-004): the three rows are byte-identical to the base (`actor-classic.tsv:149,173,191`); unit plan 10 and `units/README.md` restored to list spec 06
- [x] F2 Keep only AC-CELL-026 (drops AC-MBX-016) and AC-EVT-013.3 (drops AC-REF-001.3): 2 justified removals, 22 dependencies kept
- [x] F3 Sync the `Dependencias` blocks of `contracts/*.md` with the inventory for the five rows (classic-cell.md AC-CELL-002.1, -018, -026, AC-SUP-005; classic-system.md AC-EVT-013.3); no functional contract text changes. Result: the five blocks equal the inventory; only -026 (`classic-cell.md:1240`) and AC-EVT-013.3 (`classic-system.md:1512`) needed an edit
- [x] F4 Q-EVT-12: alternative (a) cites only N-23 and N-25; N-24 (`sys == null`) explicitly pending the Owner, not declared N/A
- [x] F5 Q-CELL-16: «ratificación» → «ratificación propuesta»
- [x] F6 Q-SCH-13: no wording implying automatic ratification; stays `proposed` until explicit Owner authorization
- [x] F7 AC-EVT-013.3: restore the original `depends_on` separator (`, `)
- [x] F8 Update ODD and HANDOFF (2 removals / 22 kept; Q-CELL-4 and AC-SYS-019 restored; review history and methodological deviations preserved)
- [x] External validation after the edits (Owner-reported, not run in this session): generate.py PASS; unit_plan.py 77 units, 0 problems; check.py PASS (known=11, new=0, stale=0); package tests 156/156 PASS in 39.549 s; cumulative diff vs base 23 files, +234/-72 = 306 lines (<= 400); total 41 s

History note: the round-1 and round-2 lines above are kept as written; their counts ("8 verified", "5 removals and 16 kept", "297 lines") are superseded by this round: 2 removals, 22 kept, size to be measured after regeneration.
Methodological deviations kept: the ODD file was written after the first row edits (see above); round 3 is written before its edits.
