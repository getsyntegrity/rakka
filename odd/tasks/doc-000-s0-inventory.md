# DOC-000.S0 — inventario y plan de reubicación (revisión 2)

Base: `feat/pekko-rust-pilot-migration` @ `8ef338a0dc80364af362af92df4146f42c7db6c9`. 302 archivos en `docs/`. Sin PR abiertos. No existe `docsold/`: no hay colisiones. No hay CI.

## Árbol actual y clasificación
- Lista por archivo: `git ls-tree -r --name-only 8ef338a0 -- docs`.
- Bilingüe (8): `en/` y `es/` con `vision/vision.md` y `architecture/{principles,documentation,migration}.md`.
- Normativa activa: `testing-policy.md`, `upstream.md`, `adr/` (1), `decisions/` (4), `inventory/` (23), `legal/` (8), `platform-ready.md` (parcialmente sustituido), `owner-batch-02.md`.
- Ingeniería activa: `unit-plan.md`, `unit-rows.tsv`, `unit-decisions.md`, `contract-map.tsv`, `cycles.md`, `implementation-order.md`, `superpowers/plans/` (50), `shared/` (4 modelos).
- Generada: `decisions.md`, `decisions/register.tsv`, `contract-map.tsv`, `progress.md`, `superpowers/plans/units/` (47); parte de `implementation-order.md`, `unit-plan.md` y `unit-decisions.md`.
- Evidencia de auditoría y certificación: `evidence/` (154, de ellos `slices/` 107).
- Histórica: `proposals/` (10), `owner-batch-01.md`, `owner-decision-package.md`, `evidence/pilot/` (3).
- Superada: sólo partes de `platform-ready.md` (D-PR-1, D-PR-3, hitos); no hay un archivo entero superado que se pueda probar.
- Investigación (`research/`, 4): referencia activa (la citan AGENTS.md y el oráculo).

## Dependencias de rutas
- `tools/package/` (rutas fijas en check, generate, unit_plan, cycles, reanchor, select_slices, decision_consistency, api_markers): inventory, decisions, contract-map, unit-*, superpowers/units, progress, implementation-order, legal, `evidence/api-markers-util-019.tsv`.
- `tools/architecture/`: `en/`, `es/`, `shared/`, `decisions/register.tsv`; `archify.sha256` fija 4 rutas bajo `shared/.../generated`; `.gitignore` ignora ese directorio.
- `tools/gates/gates.py`: `package-check` y `python-tests` declaran `docs` como entrada. `tools/parity/`: inventory (2 scripts escriben ahí).
- `cases/approved-differences.tsv`: apunta a `evidence/config-env-redaction.md` y `scheduler-wheel-settings.md`.
- `crates/`: encabezados a `legal/cleanroom/*-spec.md` (los exige check.py); comentarios a testing-policy, evidence, superpowers y inventory. `oracle/`: research. `deny.toml`: legal.
- AGENTS.md (sólo lo mergea el Owner), README.md, `skills/`, `.claude/`: testing-policy, upstream, decisions, inventory, research, evidence/pilot.
- Enlaces Markdown: los de `en/es` suben a `../../decisions.md`, `testing-policy.md`, `upstream.md`, `platform-ready.md`; `units/README.md` tiene 46.

## Árbol destino (propuesta, reemplaza a la revisión 1)
- `docs/en/`, `docs/es/`: sólo documentación humana oficial, con equivalencia EN/ES (DOC-01).
- `engineering/`: registros activos, en una sola copia y sin traducir, con la misma ruta relativa que hoy tienen bajo `docs/`.
- `docsold/`: histórico, con la misma ruta relativa. Nada de lo que está ahí se edita ni se cita como norma.
- `odd/` no cambia: es el seguimiento por tarea (ODD), no un archivo de registros. `rust/`, `cases/` y `skills/` tampoco.

## Ubicación definitiva por categoría
- `docs/en`, `docs/es`: se quedan.
- `testing-policy.md`, `upstream.md`, `adr/`, `platform-ready.md` → `docs/es/<ruta>` más traducción en `docs/en/<ruta>`. Siguen siendo normativos; no queda copia en la ruta vieja.
- `inventory/` (con README, reanchor y contratos) → `engineering/inventory/`.
- `decisions/`, `decisions.md`, `owner-batch-02.md`, `unit-decisions.md` → `engineering/` (misma ruta).
- `unit-plan.md`, `unit-rows.tsv`, `contract-map.tsv`, `cycles.md`, `implementation-order.md`, `progress.md`, `superpowers/` → `engineering/` (misma ruta).
- `evidence/` (incluida `pilot/`), `research/` → `engineering/` (misma ruta). Contenido intacto.
- `shared/architecture/` (modelos fuente) → `engineering/shared/architecture/`.
- `legal/` → `engineering/legal/`, con el trato especial de abajo.
- `proposals/`, `owner-batch-01.md`, `owner-decision-package.md` → `docsold/`.

## Legal y sala limpia
- Los 8 archivos se mueven con `git mv`, byte a byte; los logs y las similitudes son evidencia de procedencia.
- Consumidores: encabezados de `jstring.rs` y `uri.rs` (sólo comentario), la regex y los mensajes de `check.py`, `generate.py`, `deny.toml` y AGENTS.md (línea 72, incluida la regla "sólo `docs/legal/` puede mencionar GPL").
- La regex pasa a exigir la ruta nueva y deja de aceptar la vieja: la comprobación no se afloja. Un PR atómico que mergea el Owner.

## Consumidores de las rutas destino
- `gates.py`: agregar `engineering` a las entradas de `package-check` y `python-tests` antes de mover nada. Sin esto se reutilizaría evidencia vieja: sería debilitar la validación.
- `tools/package/tests/package_sandbox.py`: copiar también `engineering`. Unos 20 tests de `tools/` arman rutas `docs/...` y cambian en el mismo PR que su consumidor.
- `tools/package/`, `tools/parity/`, `tools/perf/`: rutas fijas → `engineering/...`.
- `check_bilingual.py`: documentos siguen en `docs/en|es`; registro y modelos pasan a `engineering/`. Cambian `meta.output`, `archify.sha256` y `.gitignore`; los hashes se regeneran con Archify fuera de la sesión.
- Enlaces de `docs/en|es` a decisiones, política, upstream, platform-ready y owner-batch-02: se actualizan en ambos idiomas en el PR que mueve el destino.
- `crates/`, `oracle/`, `cases/approved-differences.tsv`, `deny.toml`, README.md, `skills/`, `.claude/`: actualizar cada cita en el PR que mueve su destino.
- `owner-decisions.tsv`: se mueve sin tocar su contenido; las rutas viejas que cita quedan como texto histórico, igual que en lo que se genera de él.
- Sin symlinks ni copias puente: ocultarían cambios al hash `HEAD:docs` de los gates.

## Secuencia (cada PR deja todos los consumidores funcionando)
- S0: este plan (PR #754).
- S1 (ola segura, se conserva): los 10 archivos de `proposals/` y `owner-batch-01.md` a `docsold/`, referencias en `unit-plan.md` y `migration.md` EN+ES, índice `docsold/README.md`.
- S2: `owner-decision-package.md` y su enlace en README.md.
- S3: preparación: entradas de gates y sandbox aceptan `engineering/` (RED primero). Sólo amplía.
- S4: `research/` (comentario del oráculo, AGENTS.md).
- S5: `evidence/` (cases, `api_markers.py`, perf, comentarios de crates, AGENTS.md).
- S6: `legal/`.
- S7: núcleo del paquete (inventario, decisiones, planes, progreso) junto con `tools/package`, atómico. No cabe en 400 líneas: ver D5.
- S8: modelos de Archify y validador bilingüe.
- S9+: un documento normativo por PR a `docs/en|es`; si supera 400 líneas, PR encadenados con la ruta vieja como única fuente hasta el último.
- Los renombres puros no suman líneas cambiadas. S4 a S9 tocan AGENTS.md o rutas que AGENTS.md nombra.

## AGENTS.md: intervención del Owner
- Líneas 3 (platform-ready), 11 (evidence/pilot), 12 (upstream, reanchor), 14 (evidence), 16 a 18 (inventory, decisiones, orden, units, contract-map), 20 (planes), 21 (research).
- Líneas 22, 81, 85 (testing-policy), 72 (legal), 97 (upstream), 104 (owner-batch-02, owner-decisions).
- Regla "`owner-decisions.tsv` sólo lo edita el Owner": renombrar la ruta también es suyo.
- Cada cambio va en el mismo PR que el movimiento; esos PR los mergea el Owner.

## Riesgos
- S7: unas 1900 líneas con `docs/` en datos y generados más unas 170 en `tools/package`; el PR es grande aunque sea mecánico.
- Mientras duren S4 a S8 conviven `docs/` y `engineering/`, cada archivo en un solo sitio.
- Difiere del plan aceptado de STR-001 (olas a `en/es`, fuentes únicas en su sitio): hay que actualizar `migration.md` en EN y ES.
- Ramas abiertas que citen rutas viejas tendrán conflictos; hacer S7 sin otros PR abiertos.
- Los conteos valen para `8ef338a0`.

## Decisiones sin resolver (propuestas)
- D1: adoptar `engineering/` como carpeta aparte de `odd/`. Recomiendo sí.
- D2: rutas 1:1 dentro de `engineering/`, sin reorganizar. Recomiendo sí; la alternativa es `engineering/architecture/models`.
- D3: `legal/` a `engineering/legal/`. Recomiendo sí; la alternativa es una excepción permanente en `docs/legal/`.
- D4: `platform-ready.md` como normativa bilingüe o como registro en `engineering/`. Recomiendo bilingüe, como dice STR-001.
- D5: excepción al límite de 400 líneas para S7, sólo por sustitución de rutas y regeneración. Recomiendo sí, con el diff separado en commit de renombres y commit de rutas. Sin excepción, el núcleo se queda en `docs/`.
- D6: `evidence/pilot/` va a `engineering/`, no a `docsold/`, porque AGENTS.md lo declara evidencia histórica citada. Recomiendo sí.
- D7: registrar estas decisiones como `Q-X-n` en `owner-batch-02.md` y su TSV, como pide AGENTS.md; requiere regenerar fuera de la sesión.

## Estado
- La revisión 1 se aprobó y se publicó en PR #754; el Owner pidió revisar el árbol destino.
- El 2026-12-17 el Owner indicó empezar el plan revisado. D1 a D7 no se respondieron por separado y siguen propuestas; S1 no depende de ellas.
- S0 no movió ningún documento ni ejecutó ningún gate. S1 va en su propio PR.
