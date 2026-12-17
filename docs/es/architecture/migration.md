# STR-001.B — Inventario documental y plan de migración
Estado: las olas 2 y 3 son propuestas; este plan no mueve, traduce ni borra ningún archivo existente.

Las cantidades son archivos versionados en el commit `636134eee1dff9a25a67a9f37ce29c2464ae8354`. Regenerar la lista con `git ls-tree -r --name-only 636134ee -- docs odd skills rust .claude README.md AGENTS.md`.

## Inventario
| Rutas | Archivos | Tipo | Tratamiento |
|---|---|---|---|
| `AGENTS.md` | 1 | Reglas reservadas al Owner | Sólo lo cambia el Owner |
| `README.md`, `skills/`, `.claude/` | 6 | Punto de entrada y skills de agentes | Se quedan; traducir README en la ola 2 |
| `docs/testing-policy.md`, `docs/upstream.md`, `docs/adr/`, `docs/platform-ready.md` | 4 | Normativa escrita a mano | Ola 2 |
| `docs/inventory/pekko-2.0.0-reanchor.md`, `docs/inventory/README.md` | 2 | Referencia escrita a mano | Ola 2 |
| `docs/decisions.md`, `docs/progress.md`, `docs/implementation-order.md`, `docs/inventory/actor-classic.md`, `docs/inventory/actor-typed.md` | 5 | Generados o verificados por `tools/package` | Ola 3 |
| `docs/inventory/contracts/`, `docs/superpowers/` | 66 | Contratos, planes y specs generadas | Ola 3 |
| `docs/unit-plan.md`, `docs/unit-decisions.md`, `docs/cycles.md`, `docs/owner-batch-02.md`, `docs/research/` | 8 | Registros de trabajo | Traducir sólo cuando se vuelvan a modificar |
| `docsold/owner-batch-01.md`, `docsold/owner-decision-package.md`, `docsold/proposals/` | 12 | Registros históricos | Movidos por DOC-000.S1 y S2; no se editan ni se traducen |
| `docs/evidence/`, `odd/`, `rust/` | 15804 | Evidencia histórica | Fuente única, nunca se traduce |
| `docs/legal/` | 8 | Procedencia, citada por encabezados de crates | Se queda |
| `docs/decisions/`, `docs/contract-map.tsv`, `docs/unit-rows.tsv`, `docs/inventory/actor-classic.tsv`, `docs/inventory/actor-typed.tsv`, `docs/inventory/compared-areas.txt` | 9 | Datos legibles por máquina | Fuente única, nunca se traducen |
| `docs/shared/` | 4 | Modelos de Archify | Uno por idioma, ya en su sitio |

## Consumidores de las rutas existentes
| Consumidor | Depende de |
|---|---|
| `tools/package/` | Rutas de inventario, contratos, decisiones, planes, progreso y legal |
| `tools/parity/`, `tools/perf/`, `tools/gates/` | Rutas de inventario y evidencia |
| `crates/`, `oracle/`, `cases/`, `deny.toml` | Citas a contratos, decisiones, evidencia y specs de sala limpia |
| `AGENTS.md`, `skills/`, `.claude/` | Política de testing, upstream, decisiones e inventario |

Antes de mover una ruta, buscar todos sus consumidores: `git grep -n "<path>"`.

## Olas
- Ola 1 (STR-001): los documentos bilingües nuevos nacen en `docs/en` y `docs/es`.
- Ola 2: mover cada documento escrito a mano a `docs/en/<path>` y `docs/es/<path>` sin el `docs/` inicial, actualizando todos los consumidores en el mismo PR y sin dejar una segunda copia editable. Un movimiento que necesite `AGENTS.md` espera al Owner.
- Ola 3: los documentos generados se mueven sólo cuando `tools/package` produzca ambos idiomas, en una tarea propia autorizada.

Las olas 2 y 3 requieren aprobación del Owner, validador y verificación del paquete en verde y revisión de la traducción.
