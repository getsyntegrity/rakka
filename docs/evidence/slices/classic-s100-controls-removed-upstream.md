# Controls: filas retiradas en Pekko 2.0.0 (`impl=removed_upstream`)

Instrucción del Owner, 2026-11-29: auditar las nueve filas contra el upstream fijado, comprobar que la conducta no se movió, renombró
ni reemplazó, registrar las retiradas verificadas como `removed_upstream`, no contarlas como implementadas, no cambiar el denominador
oficial de 520 sin presentar antes la reconciliación, e informar por separado migradas, retiradas y no aplicables. No se creó ningún
`Q-*` ni se editó `owner-decisions.tsv`.

## Auditoría (upstream `9fbd2283b1cf701c90a1223bf621942c191db61f`)

| Fila | Resultado | Evidencia | Lo que sobrevive |
|---|---|---|---|
| AC-SYS-021 | `removed_upstream` | `MIMA:19`; sin `Main.scala` | nada propio |
| AC-EVT-021 | `removed_upstream` | `MIMA:43`; sin `event/jul` | claves genéricas de loggers; reglas parecidas en el módulo `slf4j` (no es port de JUL) |
| AC-JAPI-005.4 | `removed_upstream` | `MIMA:147`; `RN:267` | las utilidades del título (`japi.Util`), de AC-JAPI-005.1 |
| AC-JAPI-009.1 | `removed_upstream` | `MIMA:35`; `RN:263` | nada |
| AC-JAPI-009.2 | `removed_upstream` | `MIMA:35,36`; `RN:263` | nada |
| AC-JAPI-009.3 | `removed_upstream` | `MIMA:23,35,36`; `RN:263`; guía de migración `:163` | nada |
| AC-ASK-016 | sigue `pending` | `MIMA:58-72,77-80` | `BackoffSupervisor.props(options)` (`BackoffSupervisor.scala:29,36`), en la fuente de AC-ASK-015.1 |
| AC-UTIL-018.4 | sigue `pending` | `future-converters.excludes:26-28` | la ejecución inline: `ExecutionContext.parasitic` de Scala (`AskSupport.scala:727`, `ExecutionContextSpec.scala:190-214`) |
| AC-JAPI-004.3 | sigue `pending` | `MIMA:111-120` | las interfaces SAM de `japi/function/Function.scala`, consumidas por `japi.pf` |

`MIMA` = `actor/src/main/mima-filters/2.0.x.backwards.excludes/remove-deprecated-methods.excludes`; `RN` =
`docs/src/main/paradox/release-notes/releases-2.0.md`. La auditoría fue de texto fuente: no se leyó 1.7.1, no se inspeccionaron jars
ni se ejecutó el oráculo. Al aplicarla se volvieron a comprobar las líneas `MIMA:19,23,35,36,43,147`, `RN:259-270`, la guía `:163` y
la ausencia de los archivos.

## Reconciliación del inventario (sin cambio del denominador)

Recalculada sobre el inventario vigente al reapilar (2026-11-30). Classic: 520 en alcance + 5 excluidas = 525 filas, igual que
antes. Las seis pasan de `pending` a `removed_upstream`; `done` (100) y `partial` (106) no cambian; `pending` baja de 314 a 308. La
tabla completa por categoría está en `docs/progress.md`, sección "Migradas, retiradas y no aplicables": 93 done con implementación
propia, 7 done sin ella (4 eliminadas en 2.0.0, 3 por equivalencia documentada), 106 parciales, 308 pendientes, 6 retiradas (no
cuentan como done ni como migradas), 5 excluidas (no aplicables). Sacar las retiradas del denominador sería otra decisión del Owner
y no se hizo.

Sin mutantes nuevos en `mutation-pending.tsv` (herramientas del paquete y documentación).

La rama de integración avanzó después de reapilar (#589, Q-X-28: cinco filas `done` vuelven a `partial`). Al integrarlo, las cifras
proyectadas son 95 `done` y 111 `partial`; las 6 retiradas y los 308 pendientes no cambian. Hay que regenerar y comprobarlas al
fusionar.

Decisión del Owner que registra `removed_upstream`: PENDIENTE DE REGISTRO (el coordinador escribe aquí su identificador de
`owner-decisions.tsv`).

Las preguntas propuestas que citan estas filas (entre ellas Q-SYS-3, Q-EVT-4, Q-JAPI-1 y Q-JAPI-3) siguen `proposed`: no se
respondieron. Si alguna quedó sin objeto, lo decide el Owner.

## Citas viejas corregidas

Marcadas `(1.7.1)` en fila y contrato: `reference.conf:146` y `:147-152` (AC-JAPI-009.3), `BackoffSupervisor.scala:23,98-99`
(AC-ASK-016), `LockUtil.scala:16` (AC-UTIL-015.2). No corregida por no estar en la auditoría: `classic-cell.md` cita
`BackoffSupervisor.scala:23` en otra fila.

## RED y GREEN

Herramienta: `tools/package/tests/test_removed_upstream.py`. Primer RED, antes de tocar nada:

```text
$ uv run python -m unittest discover -s tools/package/tests -p 'test_removed_upstream.py'
ImportError: cannot import name 'removal_evidence_problem' from 'closures'
FAILED (errors=1)
```

RED por conducta, sólo con los auxiliares de `closures.py` (sin cambios en `check.py`, `generate.py`, `apply_comparison.py` ni datos):

```text
FAIL: test_applying_a_comparison_keeps_a_removed_row
FAIL: test_check_rejects_a_marker_on_a_row_that_is_not_removed
FAIL: test_check_rejects_a_removal_that_is_not_validation_documented
FAIL: test_check_rejects_a_removal_without_its_marker
FAIL: test_check_rejects_a_removed_row_still_mapped_to_a_spec
FAIL: test_progress_keeps_removed_rows_in_the_denominator_and_out_of_done   ((520, 6) != (520, 5))
FAIL: test_removed_rows_are_not_assigned_to_an_implementation_spec
FAIL: test_the_six_verified_rows_are_removed_upstream_and_the_replaced_ones_stay_pending
ERROR: test_progress_lists_removed_rows_in_their_own_section
ERROR: test_progress_separates_migrated_removed_and_not_applicable_rows
Ran 13 tests ... FAILED (failures=8, errors=2)
```

`test_check_accepts_the_repository_removals` y las dos de `RemovalEvidence` (con los auxiliares ya puestos) pasaban en ese punto:
las dos de evidencia no tienen RED propio más allá del `ImportError`. GREEN: `uv run python -m unittest discover -s
tools/package/tests` -> `Ran 74 tests ... OK`; `uv run tools/package/check.py` -> `failures=0`. La copia temporal de los tests no
tiene `upstream/pekko`, así que la existencia de la evidencia sólo la comprueba `check.py` sobre el repositorio (y los tests de
`removal_evidence_problem` con un árbol temporal).

## Hallazgos de la revisión independiente (aplicados)

| Hallazgo | Cambio | Prueba |
|---|---|---|
| `reconcile_matrix.py` trataba `removed_upstream` como si tuviera código | la fila retirada no tiene módulo Rust | `test_a_removed_row_has_no_rust_code` |
| `check.py` admitía una retirada que además fuera exclusión | la rechaza | `test_check_rejects_a_removed_row_that_is_also_excluded` |
| `test_applying_a_comparison_keeps_a_removed_row` no ejercitaba la rama `removed_upstream` | antes pone otra `validation` | caracterización: pasó al primer intento |
| la frase de AC-UTIL-019 daba la revisión por condición del merge | dice que no se cumplió al mergear y que la satisface la revisión posterior | - |
| `util/timeout.rs` decía que `new`/`of` no aplican los rechazos | «no aplican todos los rechazos» | - |

RED (`uv run python -m unittest discover -s tools/package/tests -p test_removed_upstream.py`, 15 tests, 2 fallos):
`('-', '-') != ('actor/system.rs', 'event/mod.rs')` y `'AC-SYS-021: a removed row cannot also be excluded' not found`.
GREEN: `uv run python -m unittest discover -s tools/package/tests`, 76 tests, OK.
