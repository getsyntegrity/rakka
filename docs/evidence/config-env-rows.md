# Cierre de AC-CFG-017.2 a .5: evidencia por fila (Q-CFG-38)

Registrada en `owner-decisions.tsv` (2026-11-28): «Autorizo aplicar el criterio de dependencias semánticas específicas a AC-CFG-017.2, .3, .4 y .5. No es obligatorio cerrar AC-CFG-001 si ninguna de sus cláusulas pendientes es necesaria para esos contratos. Exijo evidencia individual y revisión independiente antes de marcar cada fila como done.»
## Revisión independiente (2026-11-28)

Resultados transmitidos por el agente coordinador (el agente que implementa no hizo ni leyó las revisiones): una primera revisión independiente concluyó que AC-CFG-017.3, .4 y .5 pueden pasar a `done`, y AC-CFG-017.2 sólo después de grabar la unidad `m`. La unidad `m` se grabó después (`co-0057` a `co-0063`). La última revisión independiente (transmitida por el agente coordinador) concluyó que AC-CFG-017.2, .3, .4 y .5 pueden estar `done`. Q-CFG-38 está registrada en `owner-decisions.tsv` (2026-11-28).

Los casos `DUR-*`, `SIZE-*`, `BOOL-*`, `SPECIAL-*`, `REF-*` y `KEY` están en `tests/oracle/config-hocon.golden` y grabados como
`ch-*`; los `co-*`, en `cases/oracle-config-origin.jsonl`. AC-UTIL-002.4, la otra dependencia, estaba `done` al cerrar estas filas; es `partial` desde el 2026-11-30 (origen de varias líneas y ruta a través de un escalar, ver su nota).
`co-0055` y `co-0056` coinciden sin cambiar producción: son evidencia, no un RED.

## AC-CFG-017.2: `partial` (2026-11-30; la tabla describe el cierre anterior)

Diferencias de origen de texto conocidas y sin caso grabado: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error sobre un valor así las muestra. **No pertenecen exclusivamente a AC-CFG-017.7** (corrige lo afirmado antes aquí): las cubren también los mensajes de error que exige esta fila y Q-CFG-15 (aceptada). Por eso es `partial`.

| Cláusula | Fuente | Aserción o caso |
|---|---|---|
| unidades ns, us, ms, s, h, d y nombres largos | Typesafe Config 1.4.9, grabado con el oráculo | `DUR-MS-*`, `DUR-NS-*` |
| unidad `m` | Typesafe Config 1.4.9, grabado con el oráculo (`getDuration`) | `co-0057` (`5 m`), `co-0058` (`5m`) |
| nombres largos `nanos`, `nanoseconds`, `micros`, `microseconds`, `seconds` | Typesafe Config 1.4.9, grabado con el oráculo (`getDuration`) | `co-0059` a `co-0063` |
| sin unidad = ms; fracciones; negativos | Typesafe Config 1.4.9, grabado con el oráculo | `DUR-NUMBER`, `DUR-MS 100`, `DUR-MS 1.5 s`, `DUR-MS -1s` |
| científica; truncado hacia cero; desborde | Typesafe Config 1.4.9, grabado con el oráculo | `DUR-SCI`, `DUR-ROUND-*`, `DUR-LARGE-*` |
| mensajes `BadValue` | Typesafe Config 1.4.9, grabado con el oráculo | `DUR-ERR-*` |
| origen de entorno y `null` | Typesafe Config 1.4.9, grabado con el oráculo | `co-0001..0005`, `co-0033`, `co-0034` |
| `reference.conf` sin cambios (A2) | `reference.conf` de Pekko 2.0.0 | casos `KEY` |

| Pendiente de AC-CFG-001 | Por qué esta fila no lo necesita |
|---|---|
| A5, caso grabado de `Config::load` | los casos de la fila leen una `Config` ya construida; la conducta no depende de cómo se cargó |
| A6.2, origen de archivo | el Owner lo asignó a AC-CFG-001 (instrucción citada en su contrato); la fila ya no lo exige |
| Q-CFG-14, includes de classpath, `url`, `file` | ninguna cláusula de la fila usa `include` |
| Q-CFG-16, sobrescritura por variables con prefijo | la fila usa `${VAR}` y `${?VAR}`, no la sobrescritura por prefijo |

## AC-CFG-017.3: `partial` (2026-11-30; la tabla describe el cierre anterior)

Diferencias de origen de texto conocidas y sin caso grabado: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error sobre un valor así las muestra. **No pertenecen exclusivamente a AC-CFG-017.7** (corrige lo afirmado antes aquí): las cubren también los mensajes de error que exige esta fila y Q-CFG-15 (aceptada). Por eso es `partial`.

| Cláusula | Fuente | Aserción o caso |
|---|---|---|
| `128 KiB`, `K`, `kB`, `MB` | Typesafe Config 1.4.9, grabado con el oráculo | `SIZE 128 KiB`, `SIZE 128 K`, `SIZE 1 kB`, `SIZE 1 MB` |
| sin unidad = bytes; `getMemorySize` | Typesafe Config 1.4.9, grabado con el oráculo | `SIZE-NUMBER`, `SIZE-MEMORY` |
| `KB` falla | Typesafe Config 1.4.9, grabado con el oráculo | `SIZE 1 KB` |
| negativos y fuera de rango | Typesafe Config 1.4.9, grabado con el oráculo | `SIZE -1 KiB`, `SIZE-ERR 8 EiB`, `SIZE-ERR 8388608 TiB` |
| origen de entorno y `null` | Typesafe Config 1.4.9, grabado con el oráculo | `co-0006..0010`, `co-0035` |
| `reference.conf` sin cambios (A2) | `reference.conf` de Pekko 2.0.0 | casos `KEY` |

| Pendiente de AC-CFG-001 | Por qué esta fila no lo necesita |
|---|---|
| A5, caso grabado de `Config::load` | los casos de la fila leen una `Config` ya construida; la conducta no depende de cómo se cargó |
| A6.3, origen de archivo | el Owner lo asignó a AC-CFG-001 (instrucción citada en su contrato); la fila ya no lo exige |
| Q-CFG-14, includes de classpath, `url`, `file` | ninguna cláusula de la fila usa `include` |
| Q-CFG-16, sobrescritura por variables con prefijo | la fila usa `${VAR}` y `${?VAR}`, no la sobrescritura por prefijo |

## AC-CFG-017.4: `partial` (2026-11-30; la tabla describe el cierre anterior)

Diferencias de origen de texto conocidas y sin caso grabado: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error sobre un valor así las muestra. **No pertenecen exclusivamente a AC-CFG-017.7** (corrige lo afirmado antes aquí): las cubren también los mensajes de error que exige esta fila y Q-CFG-15 (aceptada). Por eso es `partial`.

| Cláusula | Fuente | Aserción o caso |
|---|---|---|
| `on off yes no true false` sin comillas | Typesafe Config 1.4.9, grabado con el oráculo | `BOOL on` a `BOOL false` |
| los seis entre comillas | Typesafe Config 1.4.9, grabado con el oráculo | `BOOL "on"`, `"off"`, `"true"`, `"yes"`; `co-0055` (`"no"`), `co-0056` (`"false"`) |
| `ON`, `1`, `maybe` fallan | Typesafe Config 1.4.9, grabado con el oráculo | `BOOL "ON"`, `BOOL 1`, `BOOL "maybe"` |
| origen de entorno | Typesafe Config 1.4.9, grabado con el oráculo | `co-0011..0013`, `co-0036` |
| `reference.conf` sin cambios (A2) | `reference.conf` de Pekko 2.0.0 | casos `KEY` |

| Pendiente de AC-CFG-001 | Por qué esta fila no lo necesita |
|---|---|
| A5, caso grabado de `Config::load` | los casos de la fila leen una `Config` ya construida; la conducta no depende de cómo se cargó |
| A6.4, origen de archivo | el Owner lo asignó a AC-CFG-001 (instrucción citada en su contrato); la fila ya no lo exige |
| Q-CFG-14, includes de classpath, `url`, `file` | ninguna cláusula de la fila usa `include` |
| Q-CFG-16, sobrescritura por variables con prefijo | la fila usa `${VAR}` y `${?VAR}`, no la sobrescritura por prefijo |

## AC-CFG-017.5: `partial` (2026-11-30; la tabla describe el cierre anterior)

Diferencias de origen de texto conocidas y sin caso grabado: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error sobre un valor así las muestra. **No pertenecen exclusivamente a AC-CFG-017.7**: un valor de varias líneas llega a los getters de estos literales (`x = """infinite` y salto de línea antes de `"""`: `String: 2` en Java, `String: 1` en Rakka), y las cubren la condición de esta fila sobre los mensajes de error y Q-CFG-15. Por eso es `partial` (medido con JDK 17, sin caso grabado).

| Cláusula | Fuente | Aserción o caso |
|---|---|---|
| el parser entrega texto `infinite`, `unlimited` | Typesafe Config 1.4.9, grabado con el oráculo | `SPECIAL-03`, `SPECIAL-04`, `REF-03` |
| `forever`, `never`, `default` | Typesafe Config 1.4.9, grabado con el oráculo | casos `KEY` de `pekko.io.dns.*` |
| `on`/`off` en log-dead-letters | Typesafe Config 1.4.9, grabado con el oráculo | `SPECIAL-01`, `SPECIAL-02`, `SPECIAL-05`, `SPECIAL-06` |
| `getDuration`/`getBytes` los rechazan | Typesafe Config 1.4.9, grabado con el oráculo | `SPECIAL-08`, `DUR-ERR infinite`, `SIZE-ERR unlimited` |
| origen de entorno | Typesafe Config 1.4.9, grabado con el oráculo | `co-0003`, `co-0008` |
| `reference.conf` sin cambios (A2) | `reference.conf` de Pekko 2.0.0 | casos `KEY` |

| Pendiente de AC-CFG-001 | Por qué esta fila no lo necesita |
|---|---|
| A5, caso grabado de `Config::load` | los casos de la fila leen una `Config` ya construida; la conducta no depende de cómo se cargó |
| A6.5, origen de archivo | el Owner lo asignó a AC-CFG-001 (instrucción citada en su contrato); la fila ya no lo exige |
| Q-CFG-14, includes de classpath, `url`, `file` | ninguna cláusula de la fila usa `include` |
| Q-CFG-16, sobrescritura por variables con prefijo | la fila usa `${VAR}` y `${?VAR}`, no la sobrescritura por prefijo |

Grafías de unidad sin caso grabado propio (la tabla de `units.rs` las acepta): `nano`, `nanosecond`, `micro`, `microsecond`, `milli`, `millis`, `millisecond`, `second`, `minute`, `hours`, `days`.
