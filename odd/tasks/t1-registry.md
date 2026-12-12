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

## Round 4 — targeted corrections to the independent review of round 3 (written BEFORE editing; documentary only)

Candidate `839f1c8f`, base `6c7f2f6b`, worktree `rakka-wt-t1-registry`, PR #728. Pekko First: P0 (record, correct or narrow metadata). Owner authorization: only R1-R7 below.
Seven Q stay `proposed`; nothing is ratified; no new decisions; no production, tools, scripts, `owner-decisions.tsv` or `consistency-baseline.tsv`; no contract status, `impl` or `validation` change.
Nothing is run (generators, tests, gates); generated files are regenerated externally by the Owner. Limit: 400 lines accumulated vs base after that regeneration (306 at round 3).
No subagents. Rust-Anything is mandatory: `map` was already shown to return no registered ports for this repo (round 2), so contracts are contrasted with Rust by reading the crate.

- [x] R1 Q-SCH-13: evidence reanchored to `LightArrayRevolverScheduler.scala:188-209` (`close()`/`runTask`/`TaskRunOnClose`); `SchedulerSpec.scala:667,690` (`import system.dispatcher`) acknowledged as the implicit `ExecutionContext` required by `scheduleOnce`; scheduler/driver responsibilities vs `ExecutionContext` dependency told apart; AC-SCH-009 → AC-DSP-001 preserved
- [x] R2 ODD: external HANDOFF = `/Users/pablogore/workspace/pablogore/rakka-pending-2026-12-11/t1-registry/HANDOFF.md` (outside the repository); summary of the 24 below
- [x] R3 Q-UTIL-33: cross-reference Q-X-16 (accepted: oracle JDK fixed at 17), Q-X-19 (proposed: move the oracle to JDK 21/25), Q-UTIL-11 (accepted_with_changes; JVM-specific elements, `JavaVersion.scala` among them) and Q-X-4; JDK 17 is the current oracle baseline, not an independently authorized permanent restriction; none is resolved or ratified
- [x] R4 Q-EVT-12: `startUnsubscriber()` returns `Unit` (`EventStream.scala:96-98`), `initUnsubscriber` returns `false` (`:104-106`); N-23/N-24/N-25 are identifiers of the external T1 campaign (`campaign-b/consolidation/divergences-T1.tsv:24-26`); the contradictory «en Rust no hace falta» of `AC-EVT-006.notes` removed; N-24 stays pending the Owner
- [x] R5 Q-SCH-14: allocation of `:314`, `:316`, `:323`; thread restart (`:313-323`) vs rethrow (`:328`); decision boundaries unchanged
- [x] R6 recorded as pre-existing technical debt pending Q-X-29 (historical contract untouched; see below)
- [x] R7 history preserved: no squash, rebase or force-push; the round is left uncommitted for the Owner
- [x] External regeneration and validation (Owner-reported; nothing run in the session): see "Round 4 — external validation" below

### R2 — the 24 `VERIFIED_DROP` candidates (auditable summary; detail in the external HANDOFF section 4)
Rule of round 1: drop a dependency only when neither the row's contract text nor its cited 2.0.0 lines use the dependency's subject.
- Removed (2): AC-CELL-026 (AC-MBX-016; mailbox-type comparison is in `dungeon/Dispatch.scala:78-115`) and AC-EVT-013.3 (AC-REF-001.3; `LogSource[ActorRef]` uses `a.path.toString`, `Logging.scala:339-340`).
- Preserved (22) = 16 rejected in round 1 + 6 restored by review. Restored: AC-CFG-017.2/.4/.5 (AC-CFG-001, round 2), AC-CELL-018 (AC-DSP-016), AC-SUP-005 (AC-SUP-006.1), AC-CELL-002.1 (AC-SUP-004) (round 3). Rejected in round 1 (dep): AC-SCH-011 (AC-SCH-001), AC-MBX-007 and AC-MBX-011 (AC-MBX-004), AC-REF-002 (AC-MBX-001), AC-REF-005 (AC-CELL-003), AC-CELL-002.2 (AC-SUP-004), AC-REF-007.1 and .2 (AC-CFG-013), AC-SYS-015 (AC-CFG-007, AC-EVT-015), AC-CELL-023 (AC-CFG-011), AC-DW-002 (AC-REF-015), AC-UTIL-022 (AC-UTIL-006.5), AC-MBX-021 (AC-MBX-003), AC-EVT-008 (AC-REF-016), AC-SER-010 (AC-IO-012), AC-JAPI-011 (AC-SER-002, AC-UTIL-020).
- Limit of the claim: the 22 are preserved because removal was not proven (16 by the round-1 check, 6 by review); this does not claim that each was independently proven necessary.

### R6 — pre-existing technical debt pending Q-X-29
R6 is pre-existing technical debt that this slice neither introduced nor fixes; it waits on Q-X-29 (registro de contratos eliminados en 2.0.0, accepted_with_changes, `owner-decisions.tsv:121`). The historical contract is not changed. R6 is specifically the historical contract of AC-DSP-017.1 (Owner clarification at freeze). That contract and its state are not modified; the earlier reading that included AC-JAPI-004.3 is withdrawn for R6 (its round-2 evidence reanchor is unchanged and is not part of R6).

### Round 4 — external validation (Owner-reported; nothing was run in the session)
- generate.py PASS; unit_plan.py 77 units, 0 problems; check.py PASS `decision_consistency` known=11 new=0 stale=0.
- Package tests: 156 PASS in 40.262 s; total 42 s.
- Cumulative diff vs base `6c7f2f6b`: 23 files, +260/-73 = 333 lines (limit 400), measured on the validated tree before this ODD/HANDOFF sync.
- Verified in the worktree: `owner-decisions.tsv`, `consistency-baseline.tsv`, `crates/`, `tools/`, `scripts/` and `upstream/pekko` (9fbd2283, v2.0.0) unchanged vs base; seven Q `proposed`, none ratified; 2 dependencies removed, 22 kept.
- Pending methodological limitations: (1) the committed tree differs from the validated tree only by this ODD section, so the evidence does not cover that exact tree; (2) contracts contrasted with Rust by reading `crates/` (Rust-Anything `map` has `ports: []`); (3) Q-CELL-16, Q-UTIL-33, Q-EVT-12 and Q-CFG-43 have no `texto_propuesto` in `owner-answers-T1.tsv`, so the Owner must read their sources before ratifying; (4) N-24 (`sys == null`) stays pending the Owner; (5) the ODD was written after the first row edits (round 1); (6) the 22 kept dependencies are not each proven necessary; (7) independent review, `ratify-t1.sh`, gate on the final SHA and merge are pending.

## Round 5 — targeted closure of the independent round-4 review (written BEFORE editing; documentary only)

Candidate `3b80b800` (tree `10591ca9`), base `6c7f2f6b`, worktree `rakka-wt-t1-registry`, branch `chore/t1-registry`. Pekko First: P0 (record, correct or narrow metadata). Owner authorization: only F1-F6 below. No subagents; Rust-Anything `map` still `ports: []` (contrast with Rust by reading `crates/`).
Seven Q stay `proposed`; 2 dependency removals, 22 kept; no contract, `impl`, `validation` or visibility change; `owner-decisions.tsv`, `consistency-baseline.tsv`, `crates/`, `tools/`, `scripts/`, upstream untouched. Nothing is run; no commit, push, rebase, merge or ratification. Limit: 400 lines accumulated vs base (267+/73- = 340 at 3b80b800).

- [x] F1 Q-CFG-43: load formats (.conf, .json, .properties) told apart from the three uses of `PropertiesParser` proposed in `AC-CFG-001-plan.md:87` (CONFIG_FORCE_ overrides, system properties, application.properties); JSON does not use it; the shared parser is a proposed design, not verified Typesafe Config internals; `ActorSystem.scala:280` = `ConfigFactory.load(cl)` only; internals and key conversion pending oracle; title and copies fixed; obsolete INC-01..04 claim fixed in the external HANDOFF
- [x] F2 Q-SCH-14: full overlap with AC-SCH-015 (thread creation, both `log.error` paths, scheduler marked stopped); AC-SCH-009 contract covers `close()`, not thread restart; proposed vs existing allocation told apart; neither contract modified, overlap unresolved
- [x] F3 Q-SCH-13: `SchedulerSpec.scala:665-686` (Future running `driver.close()` and `sched.close()` on `system.dispatcher`, :669) and `AbstractDispatcher.scala:247,287` (`shutdownAction` as `TaskRunOnClose`) added; Q-DSP-10 cross-referenced; AC-SCH-009 → AC-DSP-001 kept
- [x] F4 AC-DSP-017.1 / AC-JAPI-004.3: obsolete «sin reanclar» notes marked as historical (superseded by the 2026-12-11 reanchor), traceability kept
- [x] F5 AC-JAPI-004.3: FI removal evidenced by `remove-deprecated-methods.excludes:111-120`; `Function.scala` SAM interfaces exist, equivalence with each removed FI not asserted
- [x] F6 Q-DSP-12: sequence AC-DSP-016.1 and AC-DSP-017.1 first, AC-DSP-018 after, stated in the text; `affected_rows` unchanged

Round 5 result: documentary edits done in `register.tsv`, `classic-foundation/dispatch.decisions.tsv`, `decisions.md`, `owner-batch-02.md`, `actor-classic.tsv` (notes/evidence of two rows) and the external HANDOFF. Not run (Owner, externally): generate.py, unit_plan.py, check.py, tests. Generated outputs are not hand-edited; decision titles/evidence in the derived `unit-decisions.md`/`unit-plan.md` carry no changed text. Limitations: Q-CFG-43 internals and F5 SAM equivalence stay unverified; AC-SCH-009/015 overlap unresolved.
