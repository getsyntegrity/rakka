# STR-001.B — Inventario documental y plan de migración
Estado: propuesta; este plan no mueve, traduce ni borra ningún archivo.

Las cantidades son archivos versionados en el commit `830d7d573b91ff70462cd0b9b4e35a8e2d1ba91f`. Regenerar la lista con `git ls-tree -r --name-only 830d7d57 -- docs odd skills rust .claude README.md AGENTS.md`.

## Inventario
| Rutas | Archivos | Tipo | Tratamiento |
|---|---|---|---|
| `AGENTS.md` | 1 | Reglas reservadas al Owner | Se queda; sólo lo cambia el Owner |
| `README.md`, `skills/`, `.claude/` | 6 | Punto de entrada y skills de agentes | Se quedan; traducir README en la ola 2 |
| `docs/testing-policy.md`, `docs/upstream.md`, `docs/adr/`, `docs/platform-ready.md` | 4 | Normativa escrita a mano | Ola 2 |
| `docs/inventory/pekko-2.0.0-reanchor.md`, `docs/inventory/README.md` | 2 | Referencia escrita a mano | Ola 2 |
| `docs/decisions.md`, `docs/progress.md`, `docs/implementation-order.md`, `docs/inventory/actor-classic.md`, `docs/inventory/actor-typed.md` | 5 | Generados o verificados por `tools/package` | Ola 3 |
| `docs/inventory/contracts/`, `docs/superpowers/` | 66 | Contratos, planes y specs generadas | Ola 3 |
| `docs/unit-plan.md`, `docs/unit-decisions.md`, `docs/cycles.md`, `docs/owner-batch-01.md`, `docs/owner-batch-02.md`, `docs/owner-decision-package.md`, `docs/proposals/`, `docs/research/` | 20 | Registros de trabajo | Traducir sólo cuando se vuelvan a modificar |
| `docs/evidence/`, `odd/`, `rust/` | 15804 | Evidencia histórica | Fuente única, nunca se traduce |
| `docs/legal/` | 8 | Procedencia, citada por encabezados de crates | Se queda |
| `docs/decisions/`, `docs/contract-map.tsv`, `docs/unit-rows.tsv`, `docs/inventory/actor-classic.tsv`, `docs/inventory/actor-typed.tsv`, `docs/inventory/compared-areas.txt` | 9 | Datos legibles por máquina | Fuente única, nunca se traducen |

## Consumidores de las rutas existentes
| Consumidor | Depende de |
|---|---|
| `tools/package/check.py`, `tools/package/generate.py` | Rutas de inventario, contratos, decisiones, planes, progreso y legal |
| `tools/parity/`, `tools/perf/`, `tools/gates/` | Rutas de inventario y evidencia |
| `crates/`, `oracle/`, `cases/`, `deny.toml` | Citas a contratos, decisiones, evidencia y specs de sala limpia |
| `AGENTS.md`, `skills/`, `.claude/` | Política de testing, upstream, decisiones e inventario |

Antes de mover una ruta, buscar todos sus consumidores: `git grep -n "<path>"`.

## Olas
- Ola 1 (este cambio): los documentos bilingües nuevos nacen en `docs/en` y `docs/es`.
- Ola 2: por cada documento escrito a mano, agregar `docs/en/<path>` y `docs/es/<path>` sin el `docs/` inicial, actualizar todos los consumidores en el mismo PR y no dejar una segunda copia editable. Un movimiento que necesite `AGENTS.md` espera al Owner.
- Ola 3: los documentos generados se mueven sólo cuando `tools/package` produzca ambos idiomas, en una tarea propia autorizada. Los archivos generados nunca se editan a mano.

Cada ola requiere aprobación del Owner, `check_bilingual.py` y `tools/package/check.py` en verde y revisión de la traducción.
