# AC-CELL-021: specific semantic dependencies (row `partial`)

Owner instruction in the session (2026-11-28, verbatim): «Acepto el cierre mediante dependencias semánticas específicas, sin
exigir que AC-SUP-001 esté completamente cerrado. Demostrá mediante una matriz de trazabilidad que cada cláusula de
AC-SUP-001 utilizada por AC-CELL-021 está implementada y verificada. Si existe una dependencia necesaria sin resolver,
mantené AC-CELL-021 como partial. Este criterio no autoriza cierres automáticos de otros contratos.»

It applies to AC-CELL-021 only. AC-SUP-001 stays `partial`, and no other row changes state.

Rakka paths are under `crates/rakka-actor/src/actor/`. Cases are the Pekko 2.0.0 recordings of `rust/app-cases/`, replayed by
`cargo test -p rakka-actor --test recorded_pekko` (23 tests, passed at this tree). "Used" means that a path some clause of
AC-CELL-021 takes runs the clause of AC-SUP-001.

## Clauses of AC-CELL-021

| Clause | Implementation | Cases | Verdict |
|---|---|---|---|
| `receive` throws: the parent is told `ActorInterruptedException(cause)` | `cell.rs:786-789`, `cell.rs:764-767`, `fault.rs:283-297` | `ie-receive-restart`, `ie-receive-resume`, `ie-subclass`, `ie-escalated`; from a decider: `ie-decider` | verified |
| Its message is that of the cause, none included | `fault.rs:296` | `ie-receive-twice`, `ie-no-message` | verified |
| Creation: `ActorInitializationException(self, "interruption during creation", e)` | `cell.rs:911-921` (callers `cell.rs:887-905`) | `ie-prestart-stop`, `ie-constructor-stop`, `ie-prestart-actor`, `ie-ctor-actor` | verified |
| Creation: `setFailedFatally` | `cell.rs:912-913`, `cell.rs:86-89`, `cell.rs:1262-1270` | `ie-create-resume`, `ie-create-restart` | verified |
| The catcher takes it like any other exception (`FaultHandling.scala:353-359`) | each caller's own catch | `ie-decider`, `ie-pre-restart`, `ie-post-restart`, `ie-post-stop` | verified for these callers |
| A1, `ActorModelSpec.scala:423-456` | as the first row | `ie-receive-twice`; `tests/classic_interrupted_exception.rs` (5 tests) | verified |
| The thread flag is set again (`:353-359`, `ActorCell.scala:680`); A2 (`:458-478`) | none | none | excluded by Q-CELL-2 |

The other callers of the catcher have no `ie-*` case: the emergency stop (`:235`, AC-SUP-016; undecided, row 17), the
restart of a survivor (`:295`, AC-CELL-007.4) and `handleChildTerminated` (`:336`).

## Every clause of AC-SUP-001

| # | Clause or condition | Used | Reason; for a used one, implementation and observing case |
|---|---|---|---|
| 1 | An exception in `invoke` goes to `handleInvokeFailure` (`ActorCell.scala:579-581`) | yes | interrupted `receive`. `cell.rs:786-789`, `cell.rs:711-728`; `ie-receive-restart` |
| 2 | An exception in `systemInvoke` goes there too (`:542-544`) | yes | decider and creation. `cell.rs:1019-1036`, `cell.rs:880`, `cell.rs:887-905`; `ie-decider`, `ie-prestart-stop` |
| 3 | "Non-fatal": what the catcher takes, `InterruptedException` included (`FaultHandling.scala:354-358`) | yes | `fault.rs:283-287`, `cell.rs:98-110`; `ie-receive-restart` |
| 4 | Fatal errors are not supervised | no | no clause throws one; the difference is Q-SUP-6 (registered) |
| 5 | The actor suspends its mailbox (`suspendNonRecursive`, `:218`) and runs no user message until the decision | yes | `cell.rs:753`, `cell.rs:698`; `ie-receive-restart` ("next" runs after the restart), `s01-resume-subtree` |
| 6 | `setFailed(self)` for an own failure (`:222`) | yes | `cell.rs:744-752`; cleared by `cell.rs:1288-1294`; `cc-fail-restart` (`faultCreate` accepts only that mark) |
| 7 | `setFailed(child)` and that child skipped, when the message in hand is its `Failed` (`:221`) | yes | escalation and throwing decider. `cell.rs:1034`, `cell.rs:1132-1134`, `cell.rs:744-762`, `cell.rs:1159-1168`; `ie-escalated`, `ie-decider`; the perpetrator resumed: `e01-g-resumes-p` |
| 8 | A fatally failed cell keeps that mark (`:79-82`) | yes | interrupted creation. `cell.rs:86-89`; `ie-create-resume`, `ie-create-restart` |
| 9 | An already failed actor that fails again suspends again, with nothing skipped and the mark unchanged (`:222-223`; the corrected comment `:53-59`, Q-SUP-9) | yes, the fatally failed form | `ie-create-resume` and `ie-create-restart` fail a fatally failed actor again: `faultCreate` refuses it (`AssertionError`) and the parent decides again. `FailedFatally` is not `isFailed`, so Pekko takes `:222` (not `:223`); `setFailed` keeps the mark. `cell.rs:744-752`, `cell.rs:86-89`. No clause fails an actor whose `isFailed` is true (`:223`) |
| 10 | Every other child is suspended (`suspendChildren`, `:225`) | yes | any interrupted actor with children runs it. `cell.rs:754-763`; `ie-child-suspended` (the child of the interrupted actor, inside a `receive` when the parent fails, receives nothing more while the decision is held, then does); the same code: `s01-resume-subtree`, `s02-restart-subtree`, `s06-grandchild-restart` |
| 11 | `childrenNotToSuspend`: the survivors of a failed restart (`:225,:301`) | no | no clause involves a surviving child (`ie-post-restart` has none) |
| 12 | `Failed(self, cause, uid)` is sent to the parent (`:233`) | yes | creation and `postRestart` causes go unwrapped. `cell.rs:764-767`; `ie-prestart-stop`, `ie-post-restart` |
| 13 | `InterruptedException` is wrapped in `ActorInterruptedException` (`:228-230`) | yes | `fault.rs:289-297`; `ie-receive-restart`, `ie-subclass` |
| 14 | `uid = self.path.uid`: the report names the incarnation | yes | the reference carries the uid: `children.rs:71-76`, `cell.rs:1014`; every decision, e.g. `ie-receive-restart`. Dropping a stale one is AC-SUP-002 |
| 15 | The parent gets `Failed` as a system message, with no order against user messages | yes | `cell.rs:764`, `cell.rs:645-670`, `cell.rs:1004-1046`; `ie-receive-restart`. The clause promises no order; the priority is AC-CELL-013.1 |
| 16 | A new system message object for each send | no | JVM list-node rule with no observable in this row; each send here moves a new value |
| 17 | Condition: if the handling itself fails, emergency stop (`:217,:235-244`; AC-SUP-016, `pending`) | **undecided** (Q-SUP-13) | no text of this row names it, but an interrupted `receive` can reach it through public SPI (below). Not implemented in Rakka |
| 18 | The failed message stays current for `preRestart` (`ActorCell.scala:572-578`) | yes | `cell.rs:782-788`, `cell.rs:1184-1189`; `ie-receive-restart` (`msg`) |
| 19 | Receive timeout cancelled and rescheduled around a failed message (`:570,:582-584`) | no | no clause has a receive timeout |
| 20 | Restart: a new instance takes over the mailbox; the failed message is not run again (`supervision.md:59-79`) | yes | `cell.rs:1172-1209`, `cell.rs:1298-1330`; `ie-receive-restart`, `ie-receive-twice` |
| 21 | `Resume` clears the failure and the mailbox goes on (`:62-87,:136-153`) | yes | `cell.rs:1147-1169`; `ie-receive-resume` |
| 22 | A1: a suspended child runs nothing while its parent decides (`SupervisorHierarchySpec.scala:832-859`) | yes | as row 10; `s01-resume-subtree` (messages held until the decision) |
| 23 | A2, A3: the actor goes on after restarts (`SupervisorSpec.scala:311-316,389-399`) | yes | as row 20; `ie-receive-twice` |
| 24 | Dependency of AC-SUP-001, AC-CELL-013.1 (`partial`): system messages are handled | yes, only the delivery of `Failed` | `cell.rs:645-670`; `ie-escalated`. What that row lacks (its A1, Q-CELL-14: a user queue that throws) is no clause of AC-CELL-021 |

## The emergency stop (row 17): reachable from an interrupted `receive`

A send can throw. `sendSystemMessage` catches what the dispatch throws and reports it (`Dispatch.scala:136-147,226-228`),
but the report itself can throw: for a `NoStackTrace` exception it calls `getMessage` (`:143-146`). `suspendChildren`
(`FaultHandling.scala:225`) sends to a child that terminated and is still listed, so the `Suspend` becomes a `DeadLetter`
that any subscriber's mailbox receives. `EmergencyStopProbe.java` (next to this file; written by the independent review of
`0215b899`, how to run it in its header) does this with a user `MessageQueue`: Pekko 2.0.0 publishes "emergency stop:
exception in failure handling for class java.lang.InterruptedException" (3 of 3 runs before the copy and 1 after the header
was rewritten). The throw is before the send of `Failed` (`:228-233`). It is a contrived probe, not a recorded case.

The lines this row cites (`:226-234`) sit inside the `try` whose `catch` is this emergency stop (`:235-244`). Whether that
makes AC-SUP-016 a necessary dependency of AC-CELL-021 is undecided (Q-SUP-13). Nothing in it depends on what was thrown.

Rakka has no emergency stop and `fail()` (`cell.rs:738-768`) is unguarded. By reading, **unverified**: a `Suspend` to a dead,
still listed child could unwind before `Failed` is sent and leave the actor suspended with its parent never told. No test
or probe was run on Rakka for it.

## What else AC-SUP-001 lacks, read as not needed here

- The perpetrator taken from a `Failed` already handled, on paths other than those of row 7: no interrupted path of this row
  reaches it (`receive` has its own current message; a creation made again has stopped the old children).
- The strategy of a cell with no instance: no clause decides without an instance.

## Verdict

AC-CELL-021 stays **`partial`**. The one exact item: whether the emergency stop (`FaultHandling.scala:235-244`, AC-SUP-016)
is a necessary dependency of it is undecided (Q-SUP-13), and the instruction above says «Si existe una dependencia
necesaria sin resolver, mantené AC-CELL-021 como partial». The other clauses of AC-SUP-001 that this row uses are
implemented and observed by a passing recorded case. A2 and the flag stay excluded by Q-CELL-2.
