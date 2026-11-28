# Restart coordination: RED and GREEN (AC-SUP-011, AC-CELL-007.2, AC-CELL-013.2)

## RED (the only one of the slice)

`faultCreate`'s `assert(perpetrator == self)` (`FaultHandling.scala:157`) had no counterpart. The public API cannot record a child
as the perpetrator of a cell without an instance, so the unit test forces that state and calls `fault_create`.

`cargo test -p rakka-actor --lib fault_create_tests`, before the production change:

```
assertion `left == right` failed
  left: None
 right: Some("assertion failed: perpetrator == self")
test result: FAILED. 0 passed; 1 failed
```

GREEN after adding the assertion in `cell.rs`: `1 passed`; `cargo test -p rakka-actor --lib actor::`: 240 passed.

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
| `rc-watch-mid-restart` | `Watch` and `Terminate` do not wait |

Not closed: AC-CELL-007.2 and AC-CELL-013.2 (reasons in their inventory notes). No mutant was run (Q-X-23).
