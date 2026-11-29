# Propagation failures of `faultSuspend` and `faultResume` (AC-SUP-001)

Branches `slice/classic-fault-propagation-1..`, stacked on `slice/classic-emergency-stop-ready-3` (`468a7ad9`, not merged).
Owner, 2026-11-28: investigating and fixing both possible defects of `fault_suspend` and `fault_resume` is authorized.

Reconciled with the integration at `bff4a26d` on `slice/classic-fault-propagation-int-1..`, which replace the stack above for
integrating (the original branches are kept). The emergency stop is merged there. The RED and GREEN runs below, with their
test counts, are those of the original branches, taken before the integration had its own catch around the system send and
around each survivor's restart (E1, `0203d9ec`); they were not observed again on the reconciled tree.

## 1. The children lock held across the sends: reproduced without any panic

`fault_suspend` and `fault_resume` looped over `self.children.lock().unwrap().children()` in the head of a `for`, so the guard
lived as long as the loop. A send to a child that has terminated and is still listed publishes a `DeadLetter` on the sending
thread, which runs the user queue of each `DeadLetter` subscriber. A queue that does an ordinary thing there, a send through
an `ActorSelection` to a sibling (`/user/top/g/p/b`), reads the children of "p": the lock is not re-entrant and "p" blocks on
itself. Nothing throws, nothing is pathological: the public `MessageQueue` SPI, `ActorSelection` and a timing (a child that
has terminated before its parent processed the notification).

`cargo test -p rakka-actor --test classic_fault_propagation`, before the production change (exit 101):

```
test a_queue_may_reach_a_child_of_an_actor_that_is_resuming_its_children ... FAILED
test a_queue_may_reach_a_child_of_an_actor_that_is_suspending_its_children ... FAILED
thread '..' panicked at crates/rakka-actor/tests/common/mod.rs:18:9:
timed out waiting for b from the queue
test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.02s
```

Both functions now take a snapshot and send with no lock held, as `suspend_and_report` already did. After it: 2 passed.

Pekko 2.0.0 has no lock here: `childrenRefs` is an immutable value (`dungeon/Children.scala`), and `suspendChildren` /
`resumeChildren` iterate it (`FaultHandling.scala:124-153`). The expected values come from the JVM recordings of the branch
that adds them (below, "Recordings").

### Recordings (branch 2)

`fp-queue-reads-on-suspend` and `fp-queue-reads-on-resume` (`cases/scenario-fault-propagation.jsonl`, generator
`tools/parity/make_scenarios_fault_propagation.py`, mailbox `pilot.Hooked` and its twin `examples/classic-parity/hooked.rs`),
recorded from Pekko 2.0.0 with JDK 17 by `rust-anything app record` (it runs `oracle/run.sh`, never Rust): the mailbox sends
to "b" while "p" sends `Suspend` (or `Resume`) to the dead "a"; "b" receives it once resumed, and "p" and "b" process a
later message; no `Error`. The recordings came after the fix: their RED is the integration test above.
`cargo test -p rakka-actor --test recorded_pekko recorded_scenario_cases`: passed.

Mutants registered, not run (Q-X-23): `suspend-holds-the-children-lock-across-the-sends`,
`resume-holds-the-children-lock-across-the-sends`.

## 2. What a system message throws (branch 3)

Reproduced on the **original** code (`cell.rs` of `468a7ad9`, restored for that one run) with the two `cannot_be_sent` tests:
a send of "p" to the dead "a" throws, the children lock is poisoned and every later turn of "p" panics:

```
panicked at crates/rakka-actor/src/actor/cell.rs:701:35:
called `Result::unwrap()` on an `Err` value: PoisonError { .. }
timed out waiting for decided p: java.lang.IllegalStateException
test result: FAILED. 0 passed; 2 failed
```

With the lock fix of branch 1 and no other change both still failed (`timed out waiting for decided p`): what is thrown
left the turn to the uncaught handler, the actor was not marked failed, and the rest of the drained batch (the notification
that "a" died) was lost.

**Trigger: pathological**, the same as the emergency stop: a panic payload whose disposal panics, thrown by a user queue of
a `DeadLetter` subscriber (it relies on `drop_guarded` not guarding what a disposal raised, which is **not** changed here).
No ordinary failure of user code is known to escape a send in Rust. Pekko's counterpart: a `NoStackTrace` exception whose
`getMessage` throws, so the report of the send error fails (`dungeon/Dispatch.scala:136-147,226-228`).

Pekko 2.0.0: `ActorCell.systemInvoke` catches what any system message throws and calls `handleInvokeFailure(Nil, e)`
(`ActorCell.scala:527-544`), then goes on with the batch. `process_all_system_messages` now does that.

Recorded (`fp-suspend-send-fails`, `fp-resume-send-fails`; 5 identical runs each on JDK 17 before the recording), no `Error`
is published in either, the supervisor decides `IllegalStateException: unreportable`, and:

- suspend: after the `Resume` of the supervisor "p" and "b" process messages;
- resume: "p" processes messages but **"b" stays suspended for good**. The `Resume` never reached "b", the failure
  handling suspended it once more, and the one later `Resume` takes off only one of the two. This is what Pekko does; Rakka
  matches it. It is the one way found in which a propagation failure leaves an actor suspended, and changing it would diverge
  from Pekko: Q-SUP-15 (proposed).

GREEN: `cargo test -p rakka-actor --test classic_fault_propagation`: 4 passed. Mutant registered, not run (Q-X-23):
`a-throwing-system-message-is-not-a-failure-of-the-actor`.
