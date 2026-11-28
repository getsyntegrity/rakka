# A thrown InterruptedException: RED and GREEN (AC-CELL-021, CELL-009, CELL-030, SUP-011, SUP-017 A4)

Owner instruction in the session (2026-11-28), registration in `docs/decisions/owner-decisions.tsv` pending (ficha Q-CELL-2):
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
| `Mailbox.scala:288-289,313-346` | nothing | both rethrows exist only because the flag was set |
| `ActorModelSpec.scala:458-478` (flag set, nothing thrown) | nothing | the whole test |

`java.lang.InterruptedException` and `ActorInterruptedException` are now classes the runtime knows (Q-SUP-1, Q-SUP-8): an
`Exception` and a `PekkoException`. No payload: the wrapper holds nothing beyond message and cause.

Not covered, read in the source only (no case, not changed): a user queue whose `dequeue` or `hasMessages` throws it during a
turn. Rakka reports "Uncaught error from thread"; the default fork-join executor of the JVM answers it by setting the flag
and reports nothing (`ForkJoinExecutorConfigurator.scala:86-87`).

## RED, before the production change

`cargo test -p rakka-actor --test classic_interrupted_exception --test classic_queue_spi_failure --no-fail-fast`

- `..reaches_the_supervisor_wrapped..`: `left: "java.lang.InterruptedException" / right: "..ActorInterruptedException"`.
- `..fails_the_initialization_and_stops..`: `exception during creation, root cause message: [hook]` instead of `interruption
  during creation`.
- `..is_not_made_again..`: second decision `ActorInitializationException` instead of `java.lang.AssertionError`.
- `..reported_as_an_interrupted_send`: `swallowing exception during message send`.
- `an_interrupted_post_stop..` passed: **characterisation, no RED**.

GREEN: the same command, 4 and 7 tests. Recordings (next slice): 10 of the 13 `ie-*` cases and `mb-0042` diverged before the
change (`ie-post-stop`, `ie-pre-restart` and `ie-post-restart` already matched: characterisation).
