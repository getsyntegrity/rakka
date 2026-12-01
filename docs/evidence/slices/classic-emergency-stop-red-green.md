# The emergency stop (AC-SUP-016): an actor left suspended when the handling of its failure fails

Branches `slice/classic-emergency-stop-ready-1` (production and its tests), `-ready-2` (cycle breaking, this file, the matrix)
and `-ready-3` (recorded cases, harness, inventory and decisions), stacked on `d789145b` (same tree as `176fdd2d`). They replace
the local `slice/classic-emergency-stop-1..3` and `-final-1..3`, which are kept. Owner, 2026-11-28: implementing the emergency stop is authorized.
When this was written Q-SUP-13 was not registered. Earlier state: this was written before Q-SUP-13 was decided (2026-11-28, owner-decisions.tsv): AC-SUP-016 is implemented, it is not a necessary dependency of AC-CELL-021, and AC-CELL-021 is `done`.

## The defect, reproduced before any production change

`cargo test -p rakka-actor --test classic_emergency_stop` on the tree of `176fdd2d` plus the new test (exit 101). "p" stops
its child "a", waits until it has terminated while it is still listed, and throws. The `Suspend` sent to "a" becomes a
`DeadLetter`, and the user queue of a `DeadLetter` subscriber panics with a payload whose disposal panics too.

```
panicked at crates/rakka-actor/tests/classic_emergency_stop.rs:47:13:
Box<dyn Any>
panicked at crates/rakka-actor/tests/classic_emergency_stop.rs:32:13:
Box<dyn Any>
panicked at crates/rakka-actor/src/actor/cell.rs:686:35:
called `Result::unwrap()` on an `Err` value: PoisonError { .. }
panicked at crates/rakka-actor/tests/common/mod.rs:18:9:
timed out waiting for p to be gone
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.01s
```

State one second after the failure, printed by a line added to the test for one run and then removed: only
`post-stop a`; two `Uncaught error from thread` reports (`IllegalStateException: unreportable`, then the `PoisonError`).
So "p" never ran "ping", never stopped, its other child never stopped and its parent's decider was never asked. The cause was
two things in `fail()`: nothing caught what a send threw, and the guard of the children lock lived through the whole `for` that
sends the `Suspend`s, so the panic poisoned it and every later turn of "p" panicked.

The held branch `slice/classic-restarting-child-1` (`5a879c68`) was not used.

**The reproduction is pathological on purpose.** It uses a panic payload whose disposal panics, again and again, thrown by
a user queue through the public `MessageQueue` SPI. No ordinary failure of user code is known to reach the emergency stop.

## Pekko 2.0.0

`dungeon/FaultHandling.scala:214-245`: `handleInvokeFailure` wraps suspending, marking, `suspendChildren` and the `Failed` to
the parent in a `try`; its `catch` publishes `Error(e, path, clazz(actor), "emergency stop: exception in failure handling for
" + t.getClass + Logging.stackTraceFor(t))` and does `try children.foreach(stop) finally finishTerminate()`. A send reaches
the `catch` when the report of a send error fails: `dungeon/Dispatch.scala:136-147,226-228` (for a `NoStackTrace` exception
it calls `getMessage`). `event/Logging.scala:1165-1174`: `stackTraceFor` is ` (class: message)` for `NoStackTrace`, else a
line break and the JVM stack trace.

Recorded cases `es-handling-fails` and `es-only-child-gone` ("a", terminated and listed, is the only child)
(`cases/scenario-emergency-stop.jsonl`, generator `tools/parity/make_scenarios_emergency_stop.py`), from the oracle with JDK
17: one `Error` from "p", `emergency stop: exception in failure handling for class pilot.ThrownClasses$QuietFailure
(pilot.ThrownClasses$QuietFailure: boom)` with cause `IllegalStateException: unreportable`; "p" and its children run
`postStop`; the watcher of "p" gets `Terminated`; "ping" is not processed; the parent decides nothing. In `postStop` "p"
**still lists its children** (`[a, b]`, or `[a]`) and **`actorOf("late")` succeeds**: the `catch` does not call
`setTerminated` (`FaultHandling.scala:242-243`). `rust-anything app record` ran each case twice. The 30 + 30 identical runs
measured for the earlier form of `es-handling-fails`, without the `postStop` observation, were not repeated.

Not observed: the interrupted variant (Rust test only). Nor an actor with **no** child at all. The extension of `EmergencyStopProbe.java` for it was refused by the
worktree-isolation guard of the session (twice) and was dropped. Nor was it observed what becomes of "late" afterwards: it is
never stopped; it is freed without `postStop` if nothing else references it (read-only, unconfirmed).

What differs in how the report is made to fail: the JVM queue throws an exception whose `getMessage` throws; a Rust failure
has no user code in its message, so the Rust queue panics with a payload whose disposal panics (`pilot.Refusing`,
`examples/classic-parity/refusing.rs`).

## `postStop` of the emergency stop: RED, then GREEN (review finding H1)

The first implementation set `Children::Terminated` before `finish_terminate`. With the new assertions and recordings, before
moving it:

```
cargo test -p rakka-actor --test classic_emergency_stop      -> 0 passed; 2 failed
  left:  [.., "post-stop p sees []", "post-stop p spawns: Err(\"java.lang.IllegalStateException: cannot create children while terminating or terminated\")"]
  right: [.., "post-stop p sees [\"a\", \"b\"]", "post-stop p spawns: Ok(\"created\")"]
cargo test -p rakka-actor --test recorded_pekko              -> recorded_scenario_cases_match_pekko FAILED (es-handling-fails)
```

The assignment now comes after `finish_terminate()`. Both commands pass.

## Reference cycles through the dead cell: RED, then GREEN (second review)

A child holds its parent, so whatever the dead cell still holds of a child keeps both from being freed. Forgetting the children
was not enough: the restart statistics name every child granted a restart, and the failure of an escalation names its
perpetrator. Also, the old map of children was dropped under the children lock, so the user's `Drop` of a last reference ran
there. The tests keep a weak handle to a value the `Props` of each child capture. Before the production change:

```
cargo test -p rakka-actor --test classic_emergency_stop      -> 2 passed; 3 failed
  the_emergency_stop_after_a_restart_of_a_child_leaves_no_reference_cycle  timed out waiting for the cells of the children to be freed
  the_emergency_stop_of_an_escalation_leaves_no_reference_cycle            timed out waiting for the cells of the children to be freed
  a_drop_of_the_user_that_panics_with_the_last_reference_to_a_child_..     left: 2  right: 1
    (second error: IllegalStateException: drop of the props of a | Uncaught error from thread [..])
```

The emergency stop now takes the children, the restart statistics and the perpetrator, each out of its lock, and drops them with
`drop_guarded`. After it: 5 passed. The test with no restart and no escalation
(`a_failure_whose_handling_fails_stops_the_actor_and_its_children`) also checks that the children are freed; it passed from the
first run, so that part has no RED. What this does not cover: a cycle the user makes, and the child created by `postStop`: it is
never stopped; it is freed without `postStop` if nothing else references it (read-only, unconfirmed).

## GREEN

`cargo test -p rakka-actor --test classic_emergency_stop`: 5 passed.
`cargo test -p rakka-actor`: exit 0 with the new cases in `recorded_pekko`. `cargo clippy -p rakka-actor --all-targets -- -D
warnings`: exit 0. The first recording came after the implementation; its RED is the integration test above.

## Not covered; AC-SUP-016 stays `partial`

- The JVM stack trace appended for other exceptions (`stackTraceFor`) has no counterpart: Q-SUP-14 (proposed).
- Pre-existing and unfixed: `finishTerminate` is a chain of nested `finally` (`FaultHandling.scala:254-275`);
  `finish_terminate` only contains what `postStop` and `cleanUp` throw. What a later step throws skips the rest, and in the
  emergency stop also the forgetting of the children. Superseded in part: the dead-letter hand-over, the parent, the watchers
  and the unwatch each run whatever the earlier ones threw, and the emergency stop forgets the children even then
  (`classic-fault-propagation-red-green.md`, section 5).
- `resume_unwind` of `emergency_stop` (the `finally` when stopping a child itself throws): no test reaches it.
- An actor with no child (above).
- By reading, unconfirmed, outside the emergency stop: a termination that never waits for children keeps the perpetrator of an
  escalation (`terminate` replaces it only when it waits), which would be the same cycle. Not changed.
- Coverage, the full replay, the gates and mutants were not run (Q-X-23). No mutant of this change is known to be killed.

## Seen by reading only (unconfirmed, no test, not changed)

- `drop_guarded` stops one panic of a `Drop`, not one raised by disposing that panic's payload. The only known Rust trigger
  of the emergency stop relies on that hole (in the `throwable_of` of `enqueue_user`). The same hole at the `throwable_of`
  of `fail`, outside any catch, could still leave an actor suspended. Fixing `drop_guarded` would stop the test and the
  cases from reaching the emergency stop: they would need another trigger.
- `fault_suspend` and `fault_resume` hold the children lock while they send (review finding): a send that throws poisons it
  and wedges the actor, and what unwinds goes to the uncaught handler, while Pekko hands it to `handleInvokeFailure`
  (`ActorCell.scala:542-544`). AC-SUP-001. Superseded for the lock: both now send with no lock held
  (`classic-fault-propagation-red-green.md`, section 1), and what a system message throws is handed to
  `handleInvokeFailure` (section 2).
- `swallow_failed_send` did not append the message of a `NoStackTrace` cause (`Dispatch.scala:143-146`): fixed by Q-CELL-11 3/3 (`eb4d7394`).
