# Matrices de trazabilidad: AC-UTIL-001 y AC-DW-010 (2026-11-29)

Resultado: **AC-DW-010 pasa a `done`; AC-UTIL-001 sigue `partial` por Q-UTIL-30**. Sobre AC-DW-010, una revisión
independiente concluyó que puede ser `done` una vez pasen los gates; el cambio se integra solo después del gate.
No se ejecutaron el runner de gates, cobertura, `cargo deny`, replay completo ni mutantes.
Tras las correcciones de revisión, en el commit `7c50ae32`: `cargo test -p rakka-actor` (1150 pasan, 0 fallan),
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `tools/package/check.py` (`failures=0`) y
`python3.12 -m unittest discover -s tools/gates -p test_mutant_patterns.py` (8 pasan).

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
| límites negativos por unidad (`-max` válido, `-max-1` rechazado) | Timeout.scala:28 | `of` | los dos tests de límites de arriba | `TO-NEG-MAX`/`TO-NEG-OVER` (uc-0554..uc-0567) |
| `create(java.time.Duration)`, rango no negativo | Timeout.scala:49-52 | `TryFrom<std::time::Duration>` | `a_std_duration_converts_with_try_from_and_keeps_its_nanoseconds`, `a_std_duration_beyond_the_range_fails_like_scala_duration_converters_in_pekko_2_0_0` | uc-0028, uc-0029, uc-0033, uc-0034 |
| **`create` con duración negativa** | Timeout.scala:49-52 | sin entrada Rust | - | **falta** (Q-UTIL-30); uc-0032 (-250 ms) lo compara con `of` |
| conversión implícita desde una duración | Timeout.scala:54 | no hay tipo aparte: `Timeout` es la duración finita (`PekkoDuration::Finite(Timeout)`) | - | su uso en ask y resolveOne: AC-ASK-001.3 A7, AC-REF-012 |
| `toString` con unidad | case class | `Debug` derivado | - | no reproducido por decisión (Q-UTIL-2 (a)); `TO-STR-*` en las excepciones de `util_core_cases.rs` |
| ask con timeout corto falla (A1, A2) | actor-tests/src/test/scala/org/apache/pekko/actor/ActorTimeoutSpec.scala:34-45 | - | - | trasladadas a AC-ASK-001.3 A6, A7 (Q-UTIL-29) |

Observación: la alternativa (a) de Q-UTIL-2 pone como ejemplo `Timeout(100ms)`; el `Debug` actual imprime los nanosegundos.
La decisión no promete formato. Los límites negativos ya existían en el código: no se observó RED y los casos son caracterización.

### `create` negativa en Pekko 2.0.0 (Q-UTIL-30)

`oracle/run.sh util-core-case` con el id por stdin (`TimeoutLimitsOracle`; ids en `cases/oracle-ids/util-core.txt`, sin
grabación porque Rust no los produce). `<limit>` = `requirement failed: Duration is limited to +-(2^63-1)ns (ca. 292 years)`;
`<cannot X>` = `Java duration X cannot be expressed as a Scala duration`; los errores son `IllegalArgumentException`.

| Id | `create` de | Pekko 2.0.0 |
|---|---|---|
| TO-NEG-CREATE-01 | `ofNanos(-Long.MAX_VALUE)` | `<cannot PT-2562047H-47M-16.854775807S>` |
| TO-NEG-CREATE-02 | `ofNanos(Long.MIN_VALUE)` | `<cannot PT-2562047H-47M-16.854775808S>` |
| TO-NEG-CREATE-03 | `ofSeconds(-9223372036)` | `ok nanos=-9223372036000000000` |
| TO-NEG-CREATE-04 | `ofSeconds(-9223372037)` | `<limit>` |
| TO-NEG-CREATE-05 | `ofSeconds(Long.MIN_VALUE)` | `<limit>` |
| TO-NEG-CREATE-06 | `ofSeconds(Long.MIN_VALUE, 1)` | `<cannot PT-2562047788015215H-30M-7.999999999S>` |

Rust no puede expresar la entrada (`std::time::Duration` no tiene signo) y `of`/`new` no la sustituyen:
`Timeout::of(-i64::MAX, Nanoseconds)` es válido (uc-0554) mientras `create` de la misma duración falla (CREATE-01).

Dependencias parciales: ninguna (la fila no depende de otra), así que Q-X-25 no interviene.
Q-UTIL-30 (Owner 2026-11-29, owner-decisions.tsv): la fila sigue `partial` salvo que se demuestren las tres condiciones de null.

### Las tres condiciones de Q-UTIL-30

Respuesta del Owner (2026-11-29), registrada en `owner-decisions.tsv` como `accepted_with_changes`: «de acuerdo. La fila queda
partial salvo que demuestres las tres condiciones de null con evidencia (prueba o firma de la API), no con argumento. Si
std::time::Duration ya descarta el negativo, mostralo.» La recomendación a la que respondía: los errores de `create` negativa son no
aplicables sólo si (1) el sistema de tipos impide representar el estado, (2) no hay en Rust un estado semánticamente equivalente
alcanzable y (3) no se pierde conducta observable necesaria.

Vías públicas para construir un `Timeout` (`src/util/timeout.rs`; el campo es privado y no hay `From`, `Default` ni `FromStr`):
`Timeout::ZERO`, `new(i64)`, `of(i64, TimeUnit)`, `TryFrom<std::time::Duration>` y, sobre `of`,
`Config::get_millis_duration` / `get_nanos_duration`. `PekkoDuration::Finite` envuelve un `Timeout` ya construido.
Pekko: `create(d) = new Timeout(d.toScala)` y `apply(length, unit) = new Timeout(Duration(length, unit))` (Timeout.scala).

| Condición | Evidencia ejecutable | Veredicto |
|---|---|---|
| (1) la entrada de `create` no admite negativos | firma `TryFrom<std::time::Duration>`; doctest `compile_fail,E0600` sobre el `impl` (con su gemelo que compila); `std_duration_has_no_value_below_zero_for_try_from_to_receive` (`as_secs() -> u64`, `ZERO - 1 ns = None`) | **demostrada** para `std::time::Duration` como entrada |
| (2) no hay estado equivalente alcanzable | `signed_constructors_do_not_reproduce_every_rejection_of_pekko_create`: `of(-i64::MAX, Nanoseconds)` y `new(-i64::MAX)` aceptan la duración que `create` rechaza (TO-NEG-CREATE-01); caso uc-0554 | **no demostrada**: la prueba muestra lo contrario |
| (3) no se pierde conducta observable | el mismo test: 01 se acepta en silencio; 02 se rechaza con el mensaje del límite y no con «cannot be expressed»; 06 no tiene llamada equivalente | **no demostrada** |

Además, no las seis son errores: en Pekko `create` acepta duraciones negativas (CREATE-03 devuelve un valor, y uc-0032
con -250 ms); Rust sólo llega a esos valores por `of`/`new`, que es como los compara el arnés. 03, 04 y 05 coinciden por
`of(segundos, Seconds)`. Por tanto los seis ids **no** pasan al mecanismo de no aplicables (siguen en `PENDING`) y la fila
queda `partial`. A favor de la otra lectura, que no se decide aquí: `Timeout.apply(-max, NANOSECONDS)` de Pekko también
acepta el valor de 01 (uc-0554); la diferencia existe sólo en la vía `create`.

Los dos tests y los doctests son de caracterización y firma: se trajeron de `7ddf04b6`
(`slice/classic-util001-q-util-30`), **no se observó RED** y no cambia el código de producción. No se volvió a ejecutar el
oráculo: los resultados de Pekko son los de la tabla anterior.
En el commit que añade esta sección: `cargo test -p rakka-actor --test timeout_spec` (14 pasan), `--doc timeout` (2),
`--lib timeout` (20), `--test recorded_pekko util_core` (1), `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --all --check` y `tools/package/check.py` (`failures=0`). Sin gates, cobertura, replay completo ni mutantes.

Para cerrar: o una entrada con signo que reproduzca `create` (alternativa (b), API pública nueva, requiere autorización), o
una decisión del Owner que acepte la diferencia.

## AC-DW-010

| Cláusula | Pekko | Código (`src/actor/cell.rs`) | Test y caso grabado |
|---|---|---|---|
| sin watchers no hace nada | DeathWatch.scala:135 | `tell_watchers_we_died` (bucle vacío) | cualquier parada sin watchers; sin efecto observable |
| `DWN(self, true, false)` a cada watcher; tres watchers, un `Terminated` cada uno (A1) | DeathWatch.scala:138-142; actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:153-166 | `tell_watchers_we_died` | `tests/recorded_pekko.rs`; casos w20-watch-from-many-then-stop-all (tres), w11-two-watchers-one-each (uno solo cada uno) |
| salvo al padre | DeathWatch.scala:139 | `if w != self.parent` | `death_notification_tests`: `every_watcher_but_the_parent_is_notified_and_watched_by_is_emptied` |
| vacía `watchedBy`, también si un envío lanza | DeathWatch.scala:136,159-163 | `std::mem::take` antes de enviar | el test anterior y `watched_by_is_emptied_even_when_a_send_throws` |
| remotos primero | DeathWatch.scala:144-158 | - | trasladada a AC-DW-012 (Q-X-26) |
| suscripción a `AddressTerminated` | DeathWatch.scala:160-162,242-264 | - | trasladada a AC-DW-012 (Q-X-26) |

Los dos tests (`src/actor/death_notification_tests.rs`) son **de integración** según `docs/testing-policy.md` §1 (crean un
`ActorSystem` real); viven en `src/` porque necesitan internos `pub(crate)` y privados de la celda. Frontera sustituida: la
celda es real pero no se arranca, y su padre y sus watchers son referencias que registran los mensajes de sistema. La
notificación entre actores en ejecución son los casos w11 y w20. El sistema se termina en un `Drop`, también si el test
falla. La conducta ya existía: **no se observó RED** (no se altera producción para forzarlo). Mutantes
`the-parent-is-told-twice-about-the-death` y `watched-by-is-kept-when-a-send-throws` registrados, sin ejecutar
(`docs/evidence/mutation-pending.tsv`).

GREEN en el commit `7c50ae32517e968dddc6266bfa3562bf91f1a32b`, `cargo test -p rakka-actor --lib death_notification_tests`:

```text
running 2 tests
test actor::cell::death_notification_tests::every_watcher_but_the_parent_is_notified_and_watched_by_is_emptied ... ok
test actor::cell::death_notification_tests::watched_by_is_emptied_even_when_a_send_throws ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 734 filtered out; finished in 0.00s
```

Identificación de la fila responsable de las cláusulas remotas: el contrato de AC-DW-012 ya citaba `tellWatchersWeDied`.
Dependencia: AC-DW-001 `done`; Q-X-25 no interviene. Q-DW-2 acompaña a las cláusulas trasladadas.
