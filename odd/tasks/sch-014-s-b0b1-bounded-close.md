# S-B0'b1 — bounded scheduler close (AC-SCH-014; AC-SCH-009 C1)

Base `d57b96fb` (tree `7183a056`), Pekko `9fbd2283`, branch `slice/sch-014-bounded-close-b0b1`, worktree
`rakka-wt-sch014-b0b1`. Q-SCH-9 (a) (2026-12-10) and the corrected Q-SCH-12 (a) (Owner, 2026-12-11). Budget: 400
changed lines including generated files. S-B0'b2 keeps the oracle evidence and the formal closure. Not in scope: Q-SCH-10,
Q-SCH-11, park/unpark outside the production scheduler waiter. Every deterministic run is external.

Chronology deviation: this file was written after the first code edits of the slice, not before; ODD-before-code is not met.

Discovery correction (Q-SCH-12): the discovery claimed Pekko runs the pending bucket after its last wait. That premise is
withdrawn: in `nextTick` (`LightArrayRevolverScheduler.scala:330-336,364-369`) `waitNanos` is followed by the `stopped`
check, so a stop requested during the wait ends that wait and stops without the bucket it waited for.

- [x] Record Q-SCH-12 (a): `classic-dispatch.decisions.tsv`, `owner-decisions.tsv` (Owner's instruction), `owner-batch-02.md`.
  Generated files (`register.tsv`, `decisions.md`, `unit-decisions.md`) are regenerated externally (`generate.py`)
- [x] R1 behavioural RED (compiles against a scaffold with no behaviour: `TimerHooks::shutdown_timeout`, read by nothing;
  `close() -> Result<(), Throwable>`, always `Ok`; `Settings::scheduler_shutdown_timeout`, default 5 s, not mapped):
  - `the_production_wait_lasts_its_time_even_if_the_timer_thread_is_unparked` (1)
  - `a_close_during_a_wait_lets_the_wait_end_and_stops_before_the_bucket_it_waited_for` (2, 3, 4, 8 concurrent, 9)
  - `past_the_shutdown_timeout_close_fails_and_the_late_timer_releases_its_tasks_unrun` (5, 6, 7, 8 repeated)
  - `a_close_that_times_out_is_reported_and_the_system_still_terminates` (10)
  - `the_configured_shutdown_timeout_reaches_the_settings_of_the_system` (settings mapping)
  - Guards, not RED: TA now holds the timer inside a bucket until `close()` begins (no unpark), so it keeps showing that a
    stop during a bucket finishes that bucket (Q-SCH-12 distinction); the concurrent close and the refusal of new tasks
  - Synchronisation: manual time, channels, `until_closing` (refusal of a probe, bounded by `WAIT`); background closers are
    joined by the fixture after the driver is closed, so no thread outlives a test
- [x] External RED evidence (command and expected signatures in the handoff)
- [x] G1 (observed GREEN in 0f53b9d4): `run_timer` checks `closed` right after the wait; `close()` without `unpark()`; the production waiter sleeps;
  bounded wait on the existing `system::Promise` (the timer completes it with `clearAll`; on timeout `close()` drops its
  handle, so a late timer releases the tasks when it exits); `TimeoutException` `Future timed out after [<ms> milliseconds]`
  (`1 millisecond` singular, as Scala's `FiniteDuration`); settings mapped from config and into `TimerHooks`; termination
  reports a failed close like a failed callback (`Dispatcher`, `reportFailure`) and still completes
- [x] External GREEN; no REFACTOR. Generated docs regenerated externally (Q-SCH-12 only); Owner exception: 420 lines
- [ ] Independent read-only review (standalone report), reviewer's mutants if asked, PR gate ≤600 s

Open for the Owner before AC-SCH-014 → done: S-B0'b2 oracle evidence (timeout message and termination report against Pekko
2.0.0) and contract closure; `Settings` gains a public field (struct literals outside the crate need `..Default::default()`;
no release yet, so `cargo semver-checks` does not apply).

## Evidence

- RED a9db83f2 (tree b2a613f4), external `/tmp/rakka-sch014-red.vX58hV`: FMT=1, scheduler 27 passed + 4 failed, settings 2 + 1,
  the five predicted signatures (waited 666 ns; bucket ran: `["pending"]`; close blocked: `Err(Timeout)`; termination
  blocked: `None`; settings 5 s ≠ 250 ms); no compile error. GREEN applies the fmt.log hunks verbatim
- GREEN 0f53b9d4 (tree d9ca5ebf), external `/tmp/rakka-sch014-green.Bul5YS`: scheduler 31/31, settings 3/3, rustfmt and
  clippy (workspace) exit 0. Docs `/tmp/rakka-sch014-docs-final.Jg3t5t`: package check exit 0, citation problems 0,
  decision consistency known=11 new=0 stale=0, unit_plan problems=0; Pekko submodule at the pinned commit (Owner's report)
