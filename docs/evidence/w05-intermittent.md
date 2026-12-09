# `w05-watch-dead-twice-two`: intermittent replay failure

**Seen:** once, 2026-12-07, local `tools/parity/replay.py` on commit `54525b98` (production code identical to `993c6a4c`): 3810/3811, `DIVERGES: w05-watch-dead-twice-two`. The produced output of that run was not kept (the report is rewritten by each replay), so the cause below is the explanation that fits, not an observation of that run.

**Cause:** the case was not synchronized between its two `watch` commands. `do` returns when the handler publishes its result, before `w` processes the death notification of the already stopped `t`. The recording needs the second `watch` to arrive after the first `Terminated` is queued; if it arrives before, only one `Terminated` is delivered.

**Evidence:** `w05-forced-interleaving.json` queues both `watch` commands while `w` is blocked. Rakka (`classic-parity scenario`) and Pekko 2.0.0 (`oracle/run.sh scenario`, JDK 17) print byte-identical output with a single `Terminated`. This is consistent with a synchronization gap of the case, not with a semantic divergence or a runtime race specific to Rakka. Compared on commit `35921d43`; `recorded_pekko` now overlaps scenario cases, which adds load and can make the race more frequent in `cargo test` and coverage.

## Fix (case synchronization, no runtime change)

**Pekko 2.0.0 semantics** (paths under `upstream/pekko/actor/src/main/scala/org/apache/pekko/`):

- `watch` registers only if the subject is not in `watching` (`actor/dungeon/DeathWatch.scala:39-45`).
- The death notification removes it from `watching`, self-tells `Terminated` and marks it in `terminatedQueued` (`actor/dungeon/DeathWatch.scala:104-114`).
- Delivery removes the mark and drops any `Terminated` without one (`actor/dungeon/DeathWatch.scala:82-94`).
- System messages run after each user message (`dispatch/Mailbox.scala:289-290`), that is, after the command has already published its result to the harness.

So a second `watch` queued ahead of the first `Terminated` registers again, queues a second one, and only one is delivered. A second `watch` after delivery yields a second delivery. Both are Pekko behavior; the old case did not choose between them.

**RED, deterministic:** a temporary 20 ms sleep after the command publishes its result (`results.insert` in `classic-parity/scenario.rs`, `results.put` in `oracle/.../Scenario.java`; not committed). Old case against its recording: Rakka 0/20, Pekko 0/10, with byte-identical Rakka and Pekko output (one `Terminated`).

**Amended case:** `watch`, await the first `Terminated`, `watch`, await the second, then `ping`. The second await also closes the same gap before `ping`. Re-recorded with the oracle (`rust-anything app record`, JDK 17). The only output change is the added `await-events` step and the counts it implies; the final `events-now` (`pre-start`, `Terminated`, `Terminated`, `ping`) is identical to the previous recording.

**GREEN:** with the sleep, Rakka 100/100 and Pekko 20/20; without it, Rakka 500/500 and Pekko 100/100.

Not recorded as a case: the one-`Terminated` interleaving (`w05-forced-interleaving.json` stays as evidence only).
