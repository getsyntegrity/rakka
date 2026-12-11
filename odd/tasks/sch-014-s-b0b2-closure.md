# S-B0'b2 — AC-SCH-014 closure: oracle evidence, test gaps M5b/M6c/M7b, certification

Base `a49fa9bd` (tree `56d0976a`, the reviewed S-B0'b1 candidate), branch `slice/sch-014-closure-b0b2`, worktree
`rakka-wt-sch014-b0b2`, Pekko `9fbd2283`. Limit 400 changed lines for b2 (b1 keeps its 420), 820 cumulative. No production
change is planned: b2 adds tests, oracle cases and documentation. Every deterministic run is external.

## Owner decisions (2026-12-11, scoped to S-B0'b1 and S-B0'b2 only; not a general policy)

- S1 approved: this branch from `a49fa9bd`; a stacked review PR into `slice/sch-014-bounded-close-b0b1`; a final integration PR
  over 400 lines only because it holds these two reviewed slices; b1 history kept, never amended or rewritten.
- D2' approved: publish the exact b1 candidate and the independently reviewed b2 candidate. No unreviewed b2, no merge without
  a later Owner approval.
- D3(a) approved conditionally: AC-SCH-009 A1/A2 evidence satisfies the AC-SCH-014 dependency only once independently verified
  and recertified at the final b2 tip. AC-SCH-009 is not marked done; nothing is waived.
- D4 approved: re-evaluate every previously certified mutant affected by b1 and b2; the independent reviewer sets the scope.
- D1 rejected: no exception for surviving mutants or nondeterministic detection.
- Limits: PR gate ≤600 s, combined ≤900 s, coverage ≥95 % per crate, no extra budget, no retry, no infrastructure change. Over
  budget: INCOMPLETE, stop, no merge.

## Prerequisites (checked by reading, before any code)

- [x] Sandbox and M6c child process: `scripts/mutate` (identical at the integration branch `d57b96fb`) profile is `allow default`
  and denies network, Mach lookup/register, job creation and signals to other sandboxes; fork and exec are not denied, the child
  inherits the sandbox and reads/writes only under `W`. `run_tests` counts libtest lines of the parent only; `.output()` keeps
  the child's out of it. Same pattern as `classic_emergency_stop.rs:445`. Not yet observed under `sandbox-exec`: R2 runs it there
- [x] M7b test cannot deadlock: the recorder blocks on nothing. Delivery is synchronous (`EventStream::deliver`), so it reads
  `whenTerminated` at the instant of the report, on the thread of `finish`. Failure path: an assertion, then `ManualSystem`
  drop (`driver.close()`, `terminate().wait(WAIT)`), all bounded
- [x] Oracle waits: every wait has a 10 s bound, the latch holding the timer is released in `finally` and also expires by itself
  after 10 s, standard output is restored in `finally`; one JVM per case (`scheduler-case` exits)
- [x] Integration: GitHub allows merge commits and squash (rebase off), linear history not required, PRs required on the
  integration branch for admins too. The integration branch is still `d57b96fb`, an ancestor of both candidates, so a merge
  commit (keeps b1 and b2 history) or a squash (precedent #723: tree = certified tree) gives the certified tree. Condition: the
  integration branch must not move before the merge, or the tree changes and needs new certification. PR #b2 into the b1
  branch cannot fast-forward through GitHub; a merge commit there keeps the tree; the certified SHA stays the b2 tip

## Plan (AC-b2-1 … AC-b2-7)

- [x] R1 oracle cases `SCH-ST-01/02/03` (`shutdown-timeout` 250 ms, 1 ms, 0 s) in `SchedulerOracle.java`; oracle-only (the case
  holds the timer with an internal task and reads the report outside the actors, which the public API cannot do), same as
  `SCH-MC-01`: listed in `PENDING`, compared in-crate with `cases/oracle-only/scheduler.golden` by
  `a_close_past_the_shutdown_timeout_is_reported_before_termination_completes_as_in_pekko` (AC-b2-1, -2, -4, -5). Targets
  M5b (`SCH-ST-02`, `-03` message) and M7b (`terminatedWhenReported`). Fails at this commit: the golden has no `SCH-ST` line yet
- [x] R2 `a_timed_out_close_releases_tasks_whose_destructors_panic_and_the_process_survives` (AC-b2-3): child process; the child
  ends only after a thread-local of the timer thread is dropped, which std does after the thread's result, so an abort of M6c
  always comes first. Passes at this commit (no production defect); RED is against M6c
- [x] External: record the golden lines from the JVM; RED of each new test against its mutant (M5b, M6c, M7b) and against the
  missing golden; GREEN at the candidate with the golden (observed in the export, see Evidence)
- [x] G1 golden lines appended verbatim and the five `fmt.log` hunks applied, nothing else (`332fb154`)
- [x] External targeted GREEN, rustfmt and clippy at the final tip (at `c30ea0ce`; see Evidence)
- [x] Inventory: AC-SCH-014 `pending` → `partial` with note, AC-SCH-009 C1/D3(a) note, contract A1 and validation
- [x] Regenerated docs, external `generate.py` + `check.py` (AC-b2-7)
- [ ] Independent review (M9, M4b classification; D4 scope), campaign with no exception (AC-b2-6), Owner merge

## Chronology

1. 2026-12-11: worktree and branch created from `a49fa9bd`; this file written before any code change.
2. 2026-12-11: `460db8c8` this file alone; then R1 and R2 (tests, oracle cases, ids), formatted by hand: rustfmt is external.
3. 2026-12-11: RED `c44ef31b` run externally by the Owner (28 s); GREEN `332fb154` (tree `bf18c9a5`); then inventory and ODD.
4. 2026-12-11: external GREEN and docs run at `c30ea0ce` (108 s); the generated `contract-map.tsv` and `progress.md` committed.

## Evidence

- RED `c44ef31b` (tree `7e45574f`), Owner's external run `rakka-pending-2026-12-11/sch014-b0b2/red-20261211T115845Z`, script
  `s-b0b2-red.sh` sha256 `08c7c68f…` and the three patches checksum OK, rustc/cargo 1.100.0, OpenJDK 17.0.21, Darwin arm64, 28 s,
  exit 0. Tests in a `git archive` export under the `scripts/mutate` sandbox profile
- Oracle: `MVN=0`, ids equal to `cases/oracle-ids/scheduler.txt`, three runs byte-identical (sha256 `6c523ddc…`), 3 lines,
  no error. The predicted lines were right; Rakka's message plural for 1 ms (`1 millisecond`) matches
- `FMT=1` (five hunks in `scheduler_tests.rs`, applied verbatim in `332fb154`), `CLIPPY=0`
- At candidate: T1 `panicked at scheduler_tests.rs:484:28: the golden has SCH-ST-01 `, T2 ok. With the golden: both ok
- M5b (`millis == 0` plural): T1 `assertion left == right failed: SCH-ST-02`, left `…[1 milliseconds]…`, right
  `…[1 millisecond]…`; T2 ok
- M6c (`for_each(drop)` in `Pending::drop`): T2 `panicked at scheduler_tests.rs:1219:9: signal: 6 (SIGABRT)`, the child shows
  `the destructor of a pending task` then `panic in a destructor during cleanup` / `thread caused non-unwinding panic.
  aborting.`; T1 ok
- M7b (report after `done.complete`): T1 `assertion left == right failed: SCH-ST-01`, left `terminatedWhenReported=true`,
  right `terminatedWhenReported=false`; T2 ok
- F1, F2, F3 (the M5b, M6c, M7b gaps of the b1 review) now have demonstrated detection in controlled RED experiments. Formal
  mutation certification is pending (D4 campaign, no exception)
- External GREEN and docs at `c30ea0ce` (tree `2dcada7c`), Owner's run, 108 s, logs copied with SHA256SUMS to
  `rakka-pending-2026-12-11/sch014-b0b2/green-c30ea0ce`: fmt exit 0 (empty log), clippy workspace exit 0, T1 and T2 each 1
  passed 0 failed, Pekko `9fbd2283`, `generate.py` exit 0 (rows 785, decisions 343), `unit_plan.py` problems 0, `check.py` exit 0
  (rows 785, decisions 342, citation_problems 0, failures 0, consistency known 11 new 0 stale 0)
- Decisions 343 vs 342: `generate.py` prints `len(DEC)`, which includes the presentation group `Q-X-9` (status `group`);
  `check.py` counts register rows whose status is not `group` and prints it separately as `groups=1`. Same register, 343 rows
- Generated diff: only the AC-SCH-014 `pending` → `partial` status (contract map, and the counts in progress.md that include it:
  Classic, wave 1, P12, AC-SCH, the 2.0.0 re-anchor note). Not a formal certification: the D4 campaign is still pending

## S-B0'b3 — documentation-only closure of AC-SCH-014 (branch `slice/sch-014-closure-b0b3` from `74154366`)

Owner authorization (2026-12-11, explicit, AC-SCH-014 only; verbatim copy `sch014-b0b3/owner-authorization-b3.txt` sha256 `f331408b…`):
branch b3 from `74154366`, stack b1+b2+b3 ≤820 and b3 ≤400 lines, external generation and checks, reuse of the 20 mutant kills
of `74154366` only with identical relevant inputs and a favourable independent review of the final b3, a new full gate ≤600 s
at the final b3 SHA. Publication and merges need a later authorization. Certified tree `1d48aafa` ≠ b3 tree (docs/ODD only).
No production, test, oracle, case, tool or manifest change.

- [x] Phase 1, read-only: both evidence directories verify; records `62aeee92…` (INCOMPLETE, kept) and `2920f207…` recomputed;
  the three supplemental logs fail at `scheduler_tests.rs:781`; baseline PASS; 20 distinct KILLED; 424+467+73 = 964 s ≤ 1050 s
- [x] AC-SCH-014 `partial` → `done` (validation `oracle`) and its contract block; AC-SCH-009 stays `partial` with the five a2
  recertifications (a2-M6, a2-M8, a2-M9, a2-M10, a2-M11); SCH-ST-01..03 stay oracle-only, not counted in replay
- [x] External `generate.py`, `unit_plan.py` and `check.py` at `133f8276` (`gen-133f8276`, all exit 0, check failures=0); output verbatim
- [ ] Inputs identical to `74154366` outside `docs/` and `odd/`; independent review; external cold PR gate at the b3 tip
- [ ] Owner merge (b3 → b2 → b1 → integration while it is `d57b96fb`); AC-SCH-014 is closed only then
