# Restart coordination: RED and GREEN (AC-SUP-011, AC-CELL-007.2, AC-CELL-013.2)

## RED

`faultCreate`'s `assert(perpetrator == self)` (`FaultHandling.scala:157`) had no counterpart. First version (`394501fb`): a test
that forced the state found `faultCreate` going through, and `cell.rs` got an `assert!`. Review found two errors in it: its text
was hand-written (`Predef.assert(Boolean)` throws `AssertionError("assertion failed")`, no suffix), and its panic unwound the turn
without a `Failed`, while Pekko hands the `AssertionError` to `handleInvokeFailure`.

The test was rewritten first: a child whose factory failed (a real cell without an instance) is given another actor as perpetrator
while its supervisor decides (no public path does that), and the `Restart` reaches `faultCreate`. Against the `assert!`:

```
thread 't-fault-create-pekko.actor.default-dispatcher-2' panicked at crates/rakka-actor/src/actor/cell.rs:1223:9:
assertion failed: perpetrator == self
the refused second creation: Timeout
test result: FAILED. 0 passed; 1 failed
```

GREEN with `faultCreate` handing `java.lang.AssertionError: assertion failed` (an `Error`) to `handle_invoke_failure`: `1 passed`.

Test correction, without a RED of its own: that version stored the child's own reference as the "other" perpetrator, so it passed
only because the port refuses any `Some(_)` (the port writes `self` as `None`). It now stores the parent's reference and checks
that it differs from the child's. Passed when written; no production code was changed or removed to see it fail (Q-X-23).

## Recorded parity (characterisation: no RED)

7 cases `rc-*` (`cases/scenario-restart-closures.jsonl`, `tools/parity/make_scenarios_restart_closures.py`) recorded from Pekko
2.0.0 on JDK 17. The one harness addition (same in `Scenario.java` and `scenario.rs`): a decider entry `"resume|restart"` answers
in turns. The port matched all of them with no further production change. Each case gave one output in 40 oracle runs, and 40
runs of the Rust harness matched it byte for byte.

`uv run tools/parity/replay_subset.py --build --row AC-SUP-011 --row AC-CELL-013 --row AC-CELL-007 --row AC-SUP-015
--family scenario-restart-closures`: 111/111 selected cases match (a subset, not gate evidence).

| Case | What it fixes |
|---|---|
| `rc-resume-child-failed`, `rc-restart-child-fail` | creation made again while a child's `Failed` is pending; the child is never decided about |
| `rc-create-five-times` | `SupervisorHierarchySpec.scala:863-914`: six attempts, one `preStart`, no `postRestart` |
| `rc-create-then-escalate` | the creation made again forgets the failure |
| `rc-resume-mid-restart` | `Suspend` and `Resume` wait for the restart, in that order |
| `rc-dying-child-fails` | `Failed` waits for the restart |
| `rc-watch-mid-restart` | `Terminate` does not wait. It does not show whether `Watch` waits: `Terminate` lowers the state, so a deferred `Watch` would come back at once |

Not closed: AC-CELL-007.2 and AC-CELL-013.2 (reasons in their inventory notes). No mutant was run (Q-X-23).

## AC-CELL-007.4 A1 (2026-11-28)

`rc-ctor-and-hook-fail` records `SupervisorSpec.scala:421-460`: the first instance's `preRestart` throws, the second one's
constructor throws, the third works; `preRestart` runs once. 30 of 30 runs identical to the recording on Pekko 2.0.0 and on
Rakka; **characterisation, no RED, no production change**. The row stays `partial`: the text for a null `originalCause`
(pending Q-SUP-11) and the `Error` "restarting <child>" are missing. The latter is **reachable** in Pekko 2.0.0 (probe
`RestartingChildProbe.java` in this folder, with how to run it) and no exception was accepted for it.
