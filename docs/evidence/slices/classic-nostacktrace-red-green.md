# Q-CELL-11: clasificación `NoStackTrace`

Instrucción del Owner en la sesión (2026-11-28), registrada el 2026-11-28 en `owner-decisions.tsv`: «F — Q-CELL-11: acepto la alternativa B para reproducir la clasificación NoStackTrace de ActorKilledException y DeathPactException. Conservá la semántica observable del decider. Las diferencias de logging deben quedar trazadas y no se consideran excluidas automáticamente.»

## RED (antes del código de producción)

`cargo test -p rakka-actor --lib no_stack_traces`:

```
fault.rs:811:21: org.apache.pekko.actor.ActorKilledException scala.util.control.NoStackTrace
test result: FAILED. 0 passed; 1 failed
```

`cargo test -p rakka-actor --test classic_no_stack_trace --test classic_queue_spi_failure --no-fail-fast`:

```
left: ["org.apache.pekko.actor.ActorKilledException Escalate"]   right: ["... ActorKilledException Resume"]
left: ["org.apache.pekko.actor.DeathPactException Escalate"]     right: ["... DeathPactException Resume"]
timed out waiting for the log                                    (the_kill_comes_before_the_death_pact_it_causes)
test result: FAILED. 1 passed; 3 failed                          (el que pasa afirma lo que no debe cambiar)
left: [".../tq-killed/user/a|...: enqueue boom|swallowing exception during message send"]
right: [".../tq-killed/user/a|...: enqueue boom|swallowing exception during message send: enqueue boom"]
test result: FAILED. 7 passed; 1 failed
```

## GREEN

Los mismos comandos tras el cambio, más `classic_throwable_classification`, `classic_throwable_known_classes`, `classic_throwable_api` y `classic_exception_payloads`: todos `ok`.

## Oráculo (Pekko 2.0.0, JDK 17)

`rust-anything app record` de `cases/scenario-no-stack-trace.jsonl` (18) y `mb-0043`, `mb-0044` (`MBX-TQ-08..09`). Cada uno de los 20 casos repetido 30 veces en la JVM y 30 en `classic-parity` (release), comparado byte a byte con la grabación.

Una diferencia del arnés (no del runtime) salió en esa comparación: `nst-pact-restart` imprimía `class ?` para el `Terminated` que recibe `preRestart`; `scenario.rs` ahora nombra la clase.

## Conducta

- `is_a("scala.util.control.NoStackTrace")`: `ActorKilledException`, `DeathPactException` y lo declarado bajo ellas. La cadena de superclases no cambia.
- Una clase de usuario que declare ese nombre con `with_superclasses` lo sigue siendo (sin cambios); si lo declara detrás de una clase que el runtime conoce, se ignora (Q-SUP-8). En el JVM, `ActorKilledException` y `DeathPactException` son `final`: los subtipos sólo existen en Rakka.
- Envío fallido (`dungeon/Dispatch.scala:143-146`): alcanzable porque una `MessageQueue` de usuario puede lanzar en `enqueue`; el `Error` repite el mensaje, o `null`.

## No cubierto, trazado y no excluido

- `Logging.stackTraceFor` (`Logging.scala:1167`): Q-EVT-8, AC-EVT-017. La salida que Rakka ya tiene (`crates/rakka-actor/src/event/mod.rs:167-172`) imprime `(clase)` donde Pekko imprime `(clase: null)` si el mensaje de la causa es nulo.
- `Logging.Error.NoCause` (`Logging.scala:869`), el objeto nulo de un `Error` sin causa, es él mismo `NoStackTrace`: en Pekko, quien clasifique la causa de un `Error` por ese trait atrapa también los `Error` sin causa, y `stackTraceFor` lo separa antes (`:1166`, sufijo vacío). Rakka sí lo representa: `publish_error` (`crates/rakka-actor/src/actor/cell.rs`) pone como causa un `Throwable` de clase `org.apache.pekko.event.Logging$Error$NoCause$`, pero esa clase no se clasifica como `NoStackTrace`. Divergencia observable: para un suscriptor de `Error`, `cause.is_a("scala.util.control.NoStackTrace")` da `false` en Rakka y `true` en Pekko. Fuera de las dos clases de Q-CELL-11; trazada, no excluida.
- Otros `NoStackTrace` de Pekko (`SchedulerException`, `StashOverflowException`) quedan fuera de la autorización; el runtime no lanza ninguno de ellos.
