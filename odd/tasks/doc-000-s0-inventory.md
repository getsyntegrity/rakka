# DOC-000.S0 — inventario y plan de reubicación (aprobado)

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

## Árbol destino propuesto
- `docs/en/`, `docs/es/`: documentación humana (autoridad igual, DOC-01).
- En su sitio: datos y registros de fuente única (`inventory/`, `decisions/`, TSV, `legal/`, `shared/`, `evidence/`) y los generados.
- `docsold/<ruta relativa a docs/>`: sólo lo histórico.

## Mapeo exacto (ola segura, 11 archivos)
- `docs/proposals/p05-partition.md` → `docsold/proposals/p05-partition.md`
- `docs/proposals/p55-partition.md` → `docsold/proposals/p55-partition.md`
- `docs/proposals/evidence/{p55-c10-run1.txt, p55-c10-run2.txt, p55-rev4-edges.out, p55-rev4-edges.py, p55-rev4-testkit-needs.out, p55-rev4-testkit-needs.py, p55-unit-edges.out, p55-unit-edges.py}` → `docsold/proposals/evidence/` (mismos nombres)
- `docs/owner-batch-01.md` → `docsold/owner-batch-01.md`
- Condicionado a editar README.md: `docs/owner-decision-package.md` → `docsold/owner-decision-package.md`
- Todo lo demás (291): se queda. `evidence/pilot/` espera al Owner porque lo cita AGENTS.md.

## No se puede mover sin actualizar consumidores
- Todo lo de "Dependencias de rutas". Además, `unit-plan.md` cita `proposals/`, y los `.py` de `proposals/evidence/` se citan entre sí: revisar sus rutas al moverlos.

## Slices (cada uno ≤400 líneas, PR propio, revisión independiente)
- S1: los 10 archivos de `proposals/` y `owner-batch-01`, con `git mv` (renombres puros), referencias en `unit-plan.md` y `migration.md` EN+ES, y un índice `docsold/README.md`.
- S2: `owner-decision-package.md` y README.md.
- S3+: traducción a `en/es` de normativa escrita a mano, un documento por PR: `adr/0001`, `upstream.md`, `inventory/README.md`, `pekko-2.0.0-reanchor.md`, `platform-ready.md`, `testing-policy.md` (los dos últimos pueden superar 400: partir en PR encadenados).
- Después, en tarea aparte: generados bilingües (requiere cambiar `tools/package`).

## Riesgos
- Mover normativa a `docsold/` cambiaría de hecho su estado: no se propone.
- El plan aceptado de STR-001 (`architecture/migration.md`) prevé mover a `en/es`, no a `docsold/`; DOC-000 lo amplía y hay que registrarlo.
- `check_bilingual.py` no corre en ningún gate (Q-X-45): validarlo aparte.
- Si la línea base cambia, los conteos de este inventario hay que rehacerlos.

## Decisiones del Owner
- D1: ¿`docs/` final contiene sólo `en/` y `es/`, o conservan su sitio datos, legal, evidencia y modelos? Recomiendo lo segundo.
- D2: ¿`docsold/` sólo para histórico? Recomiendo sí.
- D3: ¿`evidence/` se queda? Recomiendo sí (la certificación y `cases/` la citan).
- D4: ¿mover `owner-decision-package.md` y `evidence/pilot/`? El segundo exige tocar AGENTS.md.

## Estado
- El Owner aprobó este plan en sesión (2026-12-17) y pidió el PR. D1 a D4 no se respondieron por separado: las recomendaciones siguen siendo propuestas.
- S0 es sólo lectura: no se movió ni reescribió ningún documento, no se ejecutó ningún gate y ningún slice de reubicación está iniciado.
