# A thrown InterruptedException: RED and GREEN (AC-CELL-021, CELL-009, CELL-030, SUP-011, SUP-017 A4)

Owner instruction in the session (2026-11-28), registration in `docs/decisions/owner-decisions.tsv` pending (ficha Q-CELL-2;
the «(b)» in the quotation is the letter of the decision package put to the Owner, not the card's alternative (b)):
«InterruptedException — ACCEPTED, alternativa (b). Excluir únicamente la semántica específica de interrupción de hilos de la JVM.
Preservar los comportamientos observables de supervisión, suspensión, cancelación y ciclo de vida que sean aplicables a Rust.
Mantener el denominador de 520 contratos aplicables.»

## Per clause

| Pekko | Observable part, kept | Excluded: the thread interrupt flag |
|---|---|---|
| `FaultHandling.scala:228-234` | `Failed` carries `ActorInterruptedException(cause)`, message that of the cause (subclasses included) | none |
| `ActorCell.scala:677-681` | `setFailedFatally`, `ActorInitializationException` "interruption during creation"; a later resume or restart fails with `AssertionError` | `Thread.currentThread().interrupt()` |
| `FaultHandling.scala:353-359` | what each caller logs or reports (as for any other exception) | the flag set again |
| `Dispatch.scala:137-141` | Error "interrupted during message send" | the flag set again |
| `Mailbox.scala:288-289,313-314` | nothing | thrown only because the flag was found set |
| `Mailbox.scala:330-332,343-346` | nothing: it also rethrows, after draining, what `deadLetterMailbox.systemEnqueue` throws; no path was found by which user code makes it throw (source reading) | the flag is cleared before the rethrow |
| `ActorModelSpec.scala:458-478` (flag set, nothing thrown) | nothing | the whole test |

`java.lang.InterruptedException` and `ActorInterruptedException` are now classes the runtime knows (Q-SUP-1, Q-SUP-8): an
`Exception` and a `PekkoException`. No payload: the wrapper holds nothing beyond message and cause.

## Differences that remain (source reading, no case, not changed, not decided)

- A user queue whose `dequeue` or `hasMessages` throws it during a turn: Rakka reports "Uncaught error from thread"; the
  default fork-join executor of the JVM sets the flag and reports nothing (`ForkJoinExecutorConfigurator.scala:86-87`).
- A user mailbox type that throws it while an actor is made. It is not `NonFatal`, so `ActorRefProvider.scala:721-726` does
  not wrap it: `context.actorOf` releases the name and rethrows it (`Children.scala:331-334`); for `system.actorOf`,
  `RepointableActorRef.scala:118` does not catch it either and it fails the guardian that is pointing the actor. Rakka
  catches every unwind there and answers as for any other failure. This is Q-CELL-9 (proposed), alternative (a).

## RED, before the production change

`cargo test -p rakka-actor --test classic_interrupted_exception --test classic_queue_spi_failure --no-fail-fast`

- `..reaches_the_supervisor_wrapped..`: `left: "java.lang.InterruptedException" / right: "..ActorInterruptedException"`.
- `..fails_the_initialization_and_stops..`: `exception during creation, root cause message: [hook]` instead of `interruption
  during creation`.
- `..is_not_made_again..`: second decision `ActorInitializationException` instead of `java.lang.AssertionError`.
- `..reported_as_an_interrupted_send`: `swallowing exception during message send`.
- `an_interrupted_post_stop..` passed: **characterisation, no RED**.

GREEN: the same command, 4 and 7 tests.

## Recordings (`cases/scenario-interrupted.jsonl`, `mb-0042`)

Recorded from Pekko 2.0.0 on JDK 17, 30 identical runs on the oracle and on Rust. Before the change 10 of the 13 `ie-*` cases
and `mb-0042` diverged (`ie-post-stop`, `ie-pre-restart` and `ie-post-restart` already matched: characterisation). The
`ActorModelSpec` sequence test (`messages_between_two_interruptions_are_all_processed`) was written after the code: no RED.
The `dequeue`/`hasMessages` difference above is Q-CELL-14 (proposed).

## Closing AC-CELL-021 (2026-11-28)

Owner instruction in the session (2026-11-28): «D — AC-CELL-021: completar los dos casos pendientes y cerrar el contrato
únicamente cuando todas sus cláusulas y dependencias estén verificadas.»

Recorded from Pekko 2.0.0 (JDK 17), 30 of 30 runs identical to the recording on the oracle and on Rakka. Rakka already
matched: **characterisation, no RED, no production change**.

| Clause of the row | Cases (`cases/scenario-interrupted.jsonl`) |
|---|---|
| `receive` throws: the parent is told `ActorInterruptedException(cause)` | `ie-receive-restart`, `ie-receive-resume`, `ie-subclass`, `ie-escalated`; thrown by the decider: `ie-decider` |
| Its message is that of the cause (none included) | `ie-receive-twice`, `ie-no-message` |
| The other messages are still processed | `ie-receive-twice`, `ie-receive-restart` |
| A1, `ActorModelSpec.scala:423-456` | `ie-receive-twice` (its sequence and "Ping!"), `tests/classic_interrupted_exception.rs` |
| Creation: `ActorInitializationException(self, "interruption during creation", e)` | `ie-prestart-stop`, `ie-constructor-stop` |
| Its `self` (`getActor`) | `ie-prestart-actor`, `ie-ctor-actor` |
| `setFailedFatally` | `ie-create-resume`, `ie-create-restart` |
| The children of an interrupted actor are suspended (dependency AC-SUP-001, `FaultHandling.scala:225`) | `ie-child-suspended` (added after the review of `0215b899`; 30 of 30 on both, characterisation) |
| `handleNonFatalOrInterruptedException` (`FaultHandling.scala:353-359`): what each caller does with it | `ie-decider` (system message), `ie-pre-restart`, `ie-post-restart`, `ie-post-stop`; `receive`: the first row |
| The thread is marked interrupted again (`:353-359`, `ActorCell.scala:680`); A2 (`:458-478`) | excluded by Q-CELL-2 |

The row is **`partial`**. The Owner accepted closing through specific semantic dependencies, but whether the emergency stop
(`FaultHandling.scala:235-244`, AC-SUP-016) is a necessary dependency of it is undecided (Q-SUP-13): see
`classic-cell-021-dependency-matrix.md`.

The `ActorInterruptedException` that the spec asserts on its `ask` (`ActorModelSpec.scala:103-106`) is sent by the test
actor itself before it throws; what supervision does with the exception is what the logs subscription observes.

Dependency AC-SUP-001, still `partial`: this row uses its suspension and its `Failed` to the parent. What it lacks (the
emergency stop of `FaultHandling.scala:235-244`, the perpetrator taken from a handled `Failed`, the strategy of a cell with
no instance) does not depend on what was thrown, and no text of this row names it. The emergency stop is reachable from an
interrupted `receive` when the failure handling itself throws (`EmergencyStopProbe.java`); Rakka does not implement it.

## Observed with one-off probes (not committed, not recorded)

JDK 17 and Pekko 2.0.0 on the default dispatcher, a one-thread fork-join and a one-thread thread pool; the same sequence in
Rakka. Five runs per combination, three for the `receive` row. A user queue throws, or `receive` does.

| Throws | Pekko, fork-join (default and one thread) | Pekko, thread pool | Rakka |
|---|---|---|---|
| `dequeue` | message lost, the rest processed, no `Error` | same delivery, "Uncaught error from thread" | as the thread pool |
| `hasMessages` | what exceeds the turn waits for the next send, no `Error` | same, "Uncaught error from thread" | as the thread pool |
| `receive` | the supervision `Error` only | also "Uncaught error from thread": `Interrupted while processing actor messages` | the supervision `Error` only |

With the one-thread fork-join, the three messages after a throwing `dequeue` saw `isInterrupted` true; later sends did not.

The last row corrects what the table above could suggest: the `Mailbox` rethrow that the flag causes is observable on a
thread-pool dispatcher, as a published `Error`. It is left out as a consequence of the flag, under the Owner's instruction.
The `dequeue`/`hasMessages` behaviour of Rakka is older than this slice (`report_uncaught`, #452) and unchanged by it.
