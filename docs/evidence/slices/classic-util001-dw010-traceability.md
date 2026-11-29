# Matrices de trazabilidad: AC-UTIL-001 y AC-DW-010 (2026-11-29)

Resultado: **las dos filas siguen `partial`**. Verificado por lectura de la fuente de Pekko 2.0.0, del código, de los tests y
de las grabaciones; en este slice no se ejecutaron tests ni replay, y no hubo revisión independiente. No se escribieron
tests ni casos nuevos.

Rutas abreviadas: `Timeout.scala` = `actor/src/main/scala/org/apache/pekko/util/Timeout.scala`; `DeathWatch.scala` =
`actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala`; el código y los tests son de `crates/rakka-actor`.

## AC-UTIL-001

| Cláusula | Pekko | Código | Test (`tests/timeout_spec.rs`) | Caso grabado |
|---|---|---|---|---|
| envuelve una duración finita; igualdad y hash por valor | Timeout.scala:22-23 | `src/util/timeout.rs` `Timeout(i64)` | `equality_and_hash_are_by_value_not_by_unit_including_negatives`, `negative_timeouts_with_the_same_nanoseconds_are_equal_and_hash_alike` | uc-0026, uc-0027, uc-0082 |
| `Timeout.zero` (A3) | Timeout.scala:39 | `Timeout::ZERO` | `zero_is_the_zero_timeout_whatever_the_unit` | uc-0001, uc-0023 |
| `(length, unit)` | Timeout.scala:28,44 | `Timeout::of` | `of_converts_length_and_unit_for_negative_zero_and_positive_lengths` | uc-0002, uc-0005, uc-0008, uc-0011, uc-0014, uc-0017, uc-0020, uc-0024 |
| límites positivos y mensaje (A4) | Timeout.scala:28 | `of`, `LIMIT_MESSAGE` | `of_accepts_both_exact_limits_of_every_unit`, `of_rejects_the_length_just_outside_each_limit_with_the_pekko_message`, `of_rejects_a_conversion_that_overflows_a_long_in_every_unit` | `TO-MAX`/`TO-OVER` (uc-0003..uc-0022), uc-0025 |
| negativos válidos; `Long.MinValue` rechazado (Q-UTIL-1) | Timeout.scala:23,28 | `Timeout::new` | `new_accepts_negative_zero_and_positive_nanoseconds`, `new_accepts_both_exact_limits_and_rejects_the_values_just_outside` | uc-0030, uc-0031 |
| **límites negativos por unidad** (`-max` válido, `-max-1` rechazado) | Timeout.scala:28 | `of` | los dos tests de límites de arriba | **falta**: ninguna grabación 2.0.0 (el contrato los midió en los jars) |
| `create(java.time.Duration)`, rango no negativo | Timeout.scala:49-52 | `TryFrom<std::time::Duration>` | `a_std_duration_converts_with_try_from_and_keeps_its_nanoseconds`, `a_std_duration_beyond_the_range_fails_like_scala_duration_converters_in_pekko_2_0_0` | uc-0028, uc-0029, uc-0033, uc-0034 |
| `create` con duración negativa | Timeout.scala:49-52 | `std::time::Duration` no la representa: entra por `of`/`new` | - | sólo uc-0032 (-250 ms) |
| **`create` negativa que desborda** (`ofNanos(Long.MIN_VALUE)`) | Timeout.scala:49-52 | sin entrada Rust | - | **falta**: el texto del contrato es de 1.7.1; no se sabe el de 2.0.0 |
| conversión implícita desde una duración | Timeout.scala:54 | no hay tipo aparte: `Timeout` es la duración finita (`PekkoDuration::Finite(Timeout)`) | - | su uso en ask y resolveOne: AC-ASK-001.3 A7, AC-REF-012 |
| `toString` con unidad | case class | `Debug` derivado | - | no reproducido por decisión (Q-UTIL-2 (a)); `TO-STR-*` en las excepciones de `util_core_cases.rs` |
| ask con timeout corto falla (A1, A2) | actor-tests/src/test/scala/org/apache/pekko/actor/ActorTimeoutSpec.scala:34-45 | - | - | trasladadas a AC-ASK-001.3 A6, A7 (Q-UTIL-29) |

Observación: la alternativa (a) de Q-UTIL-2 pone como ejemplo `Timeout(100ms)`; el `Debug` actual imprime los nanosegundos.
La decisión no promete formato.

Dependencias parciales: ninguna (la fila no depende de otra), así que Q-X-25 no interviene.

Para cerrar: casos del oráculo 2.0.0 para los límites negativos por unidad y para `create` negativa que desborda (o una
decisión del Owner de que esta última no es aplicable).

## AC-DW-010

| Cláusula | Pekko | Código (`src/actor/cell.rs`) | Test y caso grabado |
|---|---|---|---|
| sin watchers no hace nada | DeathWatch.scala:135 | `tell_watchers_we_died` (bucle vacío) | cualquier parada sin watchers; sin efecto observable |
| `DWN(self, true, false)` a cada watcher; tres watchers, un `Terminated` cada uno (A1) | DeathWatch.scala:138-142; actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:153-166 | `tell_watchers_we_died` | `tests/recorded_pekko.rs`; casos w20-watch-from-many-then-stop-all (tres), w11-two-watchers-one-each (uno solo cada uno) |
| **salvo al padre** | DeathWatch.scala:139 | `if w != self.parent` | **falta**: un segundo DWN al padre no es visible (el primero ya quitó la entrada de `watching`); ningún test ni caso fallaría sin la condición |
| **vacía `watchedBy`, también si un envío lanza** | DeathWatch.scala:136,159-163 | `std::mem::take` antes de enviar | **falta**: ningún test ni caso lee `watchedBy` ni distingue un segundo aviso |
| remotos primero | DeathWatch.scala:144-158 | - | trasladada a AC-DW-012 (Q-X-26) |
| suscripción a `AddressTerminated` | DeathWatch.scala:160-162,242-264 | - | trasladada a AC-DW-012 (Q-X-26) |

Identificación de la fila responsable: el contrato de AC-DW-012 ya citaba `tellWatchersWeDied` en la suscripción, el aviso a
remotos antes que locales y las fuentes DeathWatch.scala:134-164,218-265.

Dependencia: AC-DW-001 `done`; Q-X-25 no interviene.

Para cerrar: una prueba que distinga las dos cláusulas marcadas (p. ej. unitaria del crate sobre los mensajes de sistema
enviados y sobre `watched_by`), o una decisión de que, no siendo observables, basta la lectura del código.
