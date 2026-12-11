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
- [ ] External: record the golden lines from the JVM; RED of each new test against its mutant (M5b, M6c, M7b) and against the
  missing golden; GREEN at the candidate
- [ ] Inventory AC-SCH-014 and AC-SCH-009 note, regenerated docs (AC-b2-7)
- [ ] Independent review (M9, M4b classification; D4 scope), campaign with no exception (AC-b2-6), Owner merge

## Chronology

1. 2026-12-11: worktree and branch created from `a49fa9bd`; this file written before any code change.
2. 2026-12-11: `460db8c8` this file alone; then R1 and R2 (tests, oracle cases, ids), formatted by hand: rustfmt is external.

## Evidence

(none yet)
