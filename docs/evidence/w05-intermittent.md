# `w05-watch-dead-twice-two`: intermittent replay failure

**Seen:** once, 2026-12-07, local `tools/parity/replay.py` on commit `54525b98` (production code identical to `993c6a4c`): 3810/3811, `DIVERGES: w05-watch-dead-twice-two`. The produced output of that run was not kept (the report is rewritten by each replay), so the cause below is the explanation that fits, not an observation of that run.

**Cause:** the case is not synchronized between its two `watch` commands. `do` returns when the handler publishes its result, before `w` processes the death notification of the already stopped `t`. The recording needs the second `watch` to arrive after the first `Terminated` is queued; if it arrives before, only one `Terminated` is delivered.

**Evidence:** `w05-forced-interleaving.json` queues both `watch` commands while `w` is blocked. Rakka (`classic-parity scenario`) and Pekko 2.0.0 (`oracle/run.sh scenario`, JDK 17) print byte-identical output with a single `Terminated`. This is consistent with a synchronization gap of the case, not with a semantic divergence or a runtime race specific to Rakka. Compared on commit `35921d43`; `recorded_pekko` now overlaps scenario cases, which adds load and can make the race more frequent in `cargo test` and coverage.

**Open (Owner):** fix the case by waiting for the first `Terminated` before the second `watch`, and re-record it with the oracle (Q-X-12). The corpus is unchanged until then, so the case can fail again, more likely on a loaded machine.
