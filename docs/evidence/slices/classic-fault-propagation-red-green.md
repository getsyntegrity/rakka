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

RED: with the lock fix of branch 1 and no other change, both `cannot_be_sent` tests still failed with
`timed out waiting for decided p`: what is thrown left the turn to the uncaught handler, the actor was not marked failed, and
the rest of the drained batch (the notification that "a" died) was lost. Only that line was kept: the command line and the full
output of that run were not saved.

An earlier version of this section also showed a run obtained by temporarily restoring the original code of `cell.rs`. Altering
code to obtain a failure is a manual mutation (Q-X-23): that run is **not evidence** and was removed.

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
  matches it, and changing it would diverge from Pekko: Q-SUP-15 (proposed). It is the way reproduced and recorded in which a
  propagation failure leaves an actor suspended; it is not shown to be the only one (below, "Read, not confirmed").

GREEN: `cargo test -p rakka-actor --test classic_fault_propagation`: 4 passed. Mutant registered, not run (Q-X-23):
`a-throwing-system-message-is-not-a-failure-of-the-actor`.

## 3. A survivor that cannot be told to restart (branch 4)

Reconciliation: the integration got the same guard first (`restart_survivor`, E1, `0203d9ec`), with no test reaching its
branch. The merged code keeps that function only; this branch adds the test and the recorded case that reach it. What follows
about `finish_recreate` lacking the guard, and the RED, describe the original base.

Found while checking the other send sites. `finishRecreate` restarts each survivor in its own `try` and publishes
`Error("restarting <child>")` (`FaultHandling.scala:292-297`); `finish_recreate` did not, so one send that threw left every
later survivor without its `Recreate`. RED, with the changes of branches 1 and 3 in place:

```
test a_survivor_that_cannot_be_told_to_restart_does_not_leave_the_others_suspended ... FAILED
timed out waiting for b ping
test result: FAILED. 4 passed; 1 failed
```

"p" failed again with what was thrown, restarted a second time, and "b" kept the extra suspension for good. Same pathological
trigger as section 2. GREEN: 5 passed. Recorded `fp-restart-survivor-send-fails` (5 identical runs of its form without the
error listener on JDK 17, then `rust-anything app record`, which runs it twice): one `Error` "restarting <a>" with cause
`IllegalStateException: unreportable`, no new decision, "b" restarted once and processing messages. The Rust harness prints
the same bytes. The CELL harness masks the uid of the child in the message.

This is the `Error("restarting <child>")` that AC-CELL-007.4 listed as missing; `RestartingChildProbe.java` had shown it
reachable. The row is not closed here: its other missing item (Q-SUP-11) is open.

Mutant registered, not run (Q-X-23): `a-survivor-that-cannot-be-told-stops-the-other-restarts`.

## 4. Two panicking drops among the children of the emergency stop (branch 5, AC-SUP-016)

Review finding on the base. `emergency_stop` dropped the whole children map under one `drop_guarded`: a second `Drop` of the
user that panics while the first one unwinds aborts the process. RED, with the scenario in a child process of the test
binary (`cargo test -p rakka-actor --test classic_emergency_stop`):

```
test two_drops_of_the_user_that_panic_do_not_abort_the_process ... FAILED
signal: 6 (SIGABRT): .. panic in a destructor during cleanup
thread caused non-unwinding panic. aborting.
test result: FAILED. 5 passed; 1 failed
```

Each reference of the map and of the restart statistics is now dropped under a guard of its own. GREEN: 6 passed; the other
five emergency stop tests are unchanged in what they assert (their shared actors gained a second watched child for the new
variant). Pekko has no counterpart (no destructors), so there is no recorded case. `drop_guarded` itself is unchanged.
Not covered: two panicking fields inside one value of the user (a double panic in the user's own destructor), and the other
places that drop several references together (`terminate`'s `Children::Terminated` assignment, under the lock).

Mutants, not run (Q-X-23): `emergency-stop-drops-the-children-under-one-guard` is new;
`emergency-stop-drops-the-children-unguarded` was re-anchored.

## 5. `finishTerminate` skipped the death notification (branch 6)

The chain of nested `finally` of `finishTerminate` (`FaultHandling.scala:254-275`) was missing, as the emergency stop
evidence had noted. It is needed for "no actor stays suspended": handing a leftover message to dead letters publishes on the
terminating actor's thread; if that throws, `finish_terminate` skipped the `DeathWatchNotification` to the parent, so a parent
that waits for that child (stop, restart, creation) waits suspended for good, and skipped the notice to the watchers. RED:

```
test a_dead_letter_that_cannot_be_published_while_terminating_does_not_leave_the_parent_waiting ... FAILED
timed out waiting for a terminated
```

The mailbox hand-over, the parent notification, the watchers and the unwatch now each run whatever the earlier ones threw,
and the last thing thrown goes on afterwards (to `systemInvoke`'s catch, as in Pekko); the emergency stop forgets its
children even then. GREEN: 6 passed. Same pathological trigger as section 2. Recorded
`fp-dead-letter-fails-while-terminating` (5 identical runs on JDK 17): "a" and then "p" terminate, the watcher gets both, no
`Error`, no supervision decision.

Not covered by a test: a throw from the parent notification, from a watcher notification (the later watchers are then not
told, as in Pekko's `foreach`) or from the unwatch; `postStop`'s own report and the lifecycle `Debug` were already guarded.

Mutants, not run (Q-X-23): `a-dead-letter-that-throws-skips-the-death-notification` is new; `emergency-stop-does-not-terminate`
and `emergency-stop-forgets-the-children-before-post-stop` were re-anchored.

## 6. The perpetrator of a system message that throws (branch 8, AC-SUP-001)

Review finding on branch 3. `handleInvokeFailure` reads `currentMessage`: a `Failed` that is still current gives the perpetrator,
which is not suspended again, unless the actor is already failed (`FaultHandling.scala:220-224`; `handleFailure` sets it at
`:306`). The new catch passed no perpetrator. Scenario: "p" is all-for-one; its child "c" fails; "a" terminates while "p"
decides to restart; the `Suspend` that "p" sends to "a" first throws; "g" resumes "p". Same pathological trigger as section 2.

Oracle: `oracle/run.sh scenario` (JDK 17) gave 5 identical outputs, then `rust-anything app record` recorded
`fp-system-message-failure-keeps-the-perpetrator`: "c" receives its later message.

RED, `cargo test -j 4 -p rakka-actor --test classic_fault_propagation` with the new test and the production code of `78ae5efd`
(exit 101):

```
test a_system_message_that_throws_after_a_failed_child_does_not_suspend_that_child_again ... FAILED
thread 'a_system_message_that_throws_after_a_failed_child_does_not_suspend_that_child_again' (73021845) panicked at crates/rakka-actor/tests/common/mod.rs:18:9:
timed out waiting for b ping
test result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.02s
```

The Rust harness on the recorded input, same code (`./target/debug/examples/classic-parity scenario < ...stdin`), differed from
the recording only in that "c" never received "ping" (`await-events` `ok:false`).

`handle_invoke_failure` now takes `current_failed_child()`. GREEN: 7 passed; the harness prints the recorded bytes.

The other callers, read: `invoke` (a user message that throws; section 7), `supervise` (a rejected `point`), the three of
`create` and the `assert` of `fault_create` go through `handle_invoke_failure` and so take it too (of these only `invoke` has a
case of its own for the perpetrator, section 7); the strategy or decider
that throws, `Escalate` and `handle_child_terminated` already took the child. `fail_restart` still passes none: by reading, no
`Failed` can be current there (`fault_recreate` clears the current message and a `Failed` is deferred while it waits).

Mutant registered, not run (Q-X-23): `a-system-message-failure-forgets-the-perpetrator`.

## 7. The perpetrator is the sender of the current `Failed`, not the child it names (branch 9, AC-SUP-001)

Review finding on branch 8. Pekko matches `Envelope(Failed(_, _, _), child)`: the perpetrator is the envelope **sender**
(`FaultHandling.scala:221`, reached from `invoke`, `ActorCell.scala:580`, and from `systemInvoke`). `current_failed_child`
returned `failed.child` from the payload. For the system message both are the same (`handle_failure` sets that sender), but
`Failed` is public in Rakka and can arrive as a user message: since branch 8 the `invoke` caller of `handle_invoke_failure`
took the named child too, so that child was not suspended and was later resumed.

Not pathological: `preRestart` receives the escalated `Failed` as its message and an actor may send it to itself. Pekko's
`Failed` is `private[pekko]`, but the forwarded object needs no access to it, so the oracle expresses it
(`pre-restart-forward`, `throw-on: "@failed"` in `Scenario.java` and `scenario.rs`). `oracle/run.sh scenario` (JDK 17) gave 5
identical outputs, then `rust-anything app record` recorded `fp-forwarded-failed-has-no-perpetrator`: while "top" holds its
decision, "c" does not receive "ping"; it does after the `Resume`.

RED, `cargo test -j 4 -p rakka-actor --test classic_fault_propagation` with the new test and the production code of `28740303`
(exit 101):

```
test a_failed_that_an_actor_sent_to_itself_does_not_spare_the_child_it_names ... FAILED
thread 'a_failed_that_an_actor_sent_to_itself_does_not_spare_the_child_it_names' (73235445) panicked at crates/rakka-actor/tests/classic_fault_propagation.rs:439:5:
assertion failed: !snapshot_of(&world.log).iter().any(|line| line == "c ping")
test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.17s
```

The Rust harness on the recorded input, same code, differed from the recording only in that step: `await-quiet` of "c" gave
`quiet: false`.

GREEN: `current_failed_child` returns the sender of the current message when that message is a `Failed`; 8 passed and the
harness prints the recorded bytes. The cell itself, or no sender, gives `None` (which stands for `self`): neither is a child,
so nothing is skipped and no `Resume` passes the cause on, and the cell keeps no reference to itself.

Its other user, `handle_child_terminated`, calls `handleInvokeFailure(Nil, e)` in Pekko (`FaultHandling.scala:334-339`), the
same match on the same current envelope, so it takes the sender too. No case of its own tells sender and named child apart on
that path. The paths that pass the child directly (`Escalate`, a strategy or decider that throws) are inside `handle_failure`,
where the current envelope is the system one.

Read, not tested: with no sender Pekko stores `deadLetters` as the perpetrator and Rakka `self`; they differ only in
`assert(perpetrator == self)` of `faultCreate`, which needs a cell without an instance, where no user message is current.

Mutant registered, not run (Q-X-23): `the-perpetrator-is-the-child-the-failed-names`.

## Read, not confirmed: other ways an actor may stay suspended

Read in the source only: no test, no oracle case, and not known to be reachable.

- A restarting or terminating parent waits for a child, and the send of `terminate()` to a child that is dead but still listed,
  or the unwatch to a dead watched actor, throws (`cell.rs` `terminate`, `unwatch_watched_actors`, `stop_actor`): what follows
  in the function is skipped. `FaultHandling.scala:180-212` reads the same way.
- A throw inside `watched_actor_terminated` before `handle_child_terminated`: the child is not removed and a parent that waits
  for it goes on waiting.

## Other places that send while a lock is held (read, not all tested)

- `cell.rs`: after branch 1 no send to a child, the parent or a watcher runs with the children lock or the state lock held
  (`suspend_and_report`, `process_failure`, `terminate`, `fault_create`, `finish_recreate`, `emergency_stop`, `stop_actor`,
  `tell_watchers_we_died`, `unwatch_watched_actors`, `supervise` take a snapshot or release first).
- `repointable.rs`: `send_system` and `tell` release the lock before they send to a started cell; `replace_with` sends from
  the `HandingOver` state without holding it.
- `event/mod.rs`: `deliver` releases the subscribers lock before it tells them.
- Not changed, by reading: `terminate` assigns `Children::Terminated` under the children lock, so what that drops is dropped
  under it.

## Not done

- `drop_guarded` is unchanged: it stops one panic, not one raised by disposing that panic's payload. Both the emergency stop
  tests and the `cannot_be_sent` tests reach their path only through that hole; closing it would leave them with no trigger.
  The same hole at the `throwable_of` of `fail` and of the new catch could still let a repeatedly panicking payload escape.
- No ordinary (non-pathological) failure of user code that throws out of a send was found. The non-pathological trigger found
  is re-entrancy (section 1).
- Coverage, the gates, the full replay and mutants were not run (Q-X-23, battery power).
