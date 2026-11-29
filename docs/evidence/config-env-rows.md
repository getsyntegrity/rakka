# Cierre de AC-CFG-017.2 a .5: evidencia por fila (Q-CFG-38)

Transmitida por el agente coordinador el 2026-11-28 como autorización del Owner para registrarla; el agente que implementa no la recibió del Owner y no editó `owner-decisions.tsv`: «Autorizo aplicar el criterio de dependencias semánticas específicas a AC-CFG-017.2, .3, .4 y .5. No es obligatorio cerrar AC-CFG-001 si ninguna de sus cláusulas pendientes es necesaria para esos contratos. Exijo evidencia individual y revisión independiente antes de marcar cada fila como done.»
## Revisión independiente (2026-11-28)

Resultado transmitido por el agente coordinador (el agente que implementa no la hizo ni la leyó): una revisión independiente concluyó que AC-CFG-017.3, .4 y .5 pueden pasar a `done`, y AC-CFG-017.2 sólo después de grabar la unidad `m`. Los casos `co-0057` a `co-0063` se grabaron después de esa revisión y no fueron revisados de nuevo. Q-CFG-38 sigue `proposed` hasta que el Owner la registre.

Los casos `DUR-*`, `SIZE-*`, `BOOL-*`, `SPECIAL-*`, `REF-*` y `KEY` están en `tests/oracle/config-hocon.golden` y grabados como
`ch-*`; los `co-*`, en `cases/oracle-config-origin.jsonl`. AC-UTIL-002.4, la otra dependencia, está `done`.
`co-0055` y `co-0056` coinciden sin cambiar producción: son evidencia, no un RED.

## AC-CFG-017.2: `done`

Diferencias de origen de texto conocidas y sin caso grabado, que pertenecen a AC-CFG-017.7 y no a esta fila: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error de esta fila sobre un valor así las muestra.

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

## AC-CFG-017.3: `done`

Diferencias de origen de texto conocidas y sin caso grabado, que pertenecen a AC-CFG-017.7 y no a esta fila: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error de esta fila sobre un valor así las muestra.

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

## AC-CFG-017.4: `done`

Diferencias de origen de texto conocidas y sin caso grabado, que pertenecen a AC-CFG-017.7 y no a esta fila: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error de esta fila sobre un valor así las muestra.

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

## AC-CFG-017.5: `done`

Diferencias de origen de texto conocidas y sin caso grabado, que pertenecen a AC-CFG-017.7 y no a esta fila: una cadena de comillas triples de varias líneas lleva en Typesafe Config la línea donde termina (Rust, donde empieza); un objeto o lista unidos de varias líneas son `String: a-b` (Rust, una sola línea). Un error de esta fila sobre un valor así las muestra.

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
