# DOC-000.S0 — inventario y plan de reubicación (revisión 4)

Base: `feat/pekko-rust-pilot-migration` @ `8ef338a0dc80364af362af92df4146f42c7db6c9`. 302 archivos en `docs/`. Sin PR abiertos al tomar la base. No existe `docsold/`: no hay colisiones. No hay CI.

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

## Árbol destino (Q-X-48 y Q-X-49)
- `docs/`: exclusivamente `en/` y `es/`, documentación humana oficial con equivalencia EN/ES (DOC-01).
- `engineering/`: registros activos y datos fuente canónicos, en una sola copia y sin traducir, con la misma ruta relativa que hoy tienen bajo `docs/` (estrategia de migración, no una organización definitiva).
- `docsold/`: histórico, con la misma ruta relativa. Nada de lo que está ahí se edita ni se cita como norma.
- `odd/` no cambia: es el seguimiento por tarea (ODD), no un archivo de registros. `rust/`, `cases/` y `skills/` tampoco.

## Ubicación definitiva por categoría
- `docs/en`, `docs/es`: se quedan.
- `testing-policy.md`, `upstream.md`, `adr/`, `platform-ready.md` (Q-X-51) → `docs/es/<ruta>` más traducción en `docs/en/<ruta>`. Siguen siendo normativos; no queda copia en la ruta vieja.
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

## Platform Ready (Q-X-51)
- La versión EN/ES conserva la sección de sustitución de STR-001: D-PR-1, D-PR-3 y la tabla de hitos quedan marcadas como historia (PR-M0 a PR-M5), D-PR-6 modificada, y D-PR-4 y D-PR-15 leídas con los hitos vigentes.
- Ningún texto sustituido pasa a presentarse como vigente. Si la traducción necesita decidir algo, se detiene y se pregunta.

## Consumidores de las rutas destino
- `gates.py`: agregar `engineering` a las entradas de `package-check` y `python-tests` antes de mover nada. Sin esto se reutilizaría evidencia vieja: sería debilitar la validación.
- `tools/package/tests/package_sandbox.py`: copiar también `engineering`. Unos 20 tests de `tools/` arman rutas `docs/...` y cambian en el mismo PR que su consumidor.
- `tools/package/`, `tools/parity/`, `tools/perf/`: rutas fijas → `engineering/...`.
- `check_bilingual.py`: documentos siguen en `docs/en|es`; registro y modelos pasan a `engineering/`. Cambian `meta.output`, `archify.sha256` y `.gitignore`; los hashes se regeneran con Archify fuera de la sesión.
- Enlaces de `docs/en|es` a decisiones, política, upstream, platform-ready y owner-batch-02: se actualizan en ambos idiomas en el PR que mueve el destino.
- `crates/`, `oracle/`, `cases/approved-differences.tsv`, `deny.toml`, README.md, `skills/`, `.claude/`: actualizar cada cita en el PR que mueve su destino.
- `owner-decisions.tsv`: se mueve sin tocar su contenido; las rutas viejas que cita quedan como texto histórico, igual que en lo que se genera de él.
- Sin symlinks ni copias puente: ocultarían cambios al hash `HEAD:docs` de los gates.

## Secuencia (cada PR ≤400 líneas y con sus consumidores funcionando)
- S0: este plan y el registro de decisiones (PR #754).
- S1: `proposals/` y `owner-batch-01.md` a `docsold/` (PR #755, abierto, sin ampliar).
- S2: `owner-decision-package.md` y su enlace en README.md.
- S3: entradas de gates y sandbox aceptan `engineering/` (RED primero). Sólo amplía.
- S4 `research/`; S5 `evidence/`, incluida `pilot/` (Q-X-53); S6 `legal/` (Q-X-50).
- S7-0, S7a a S7n y S7-R: núcleo del paquete por familias, ver abajo.
- S8: modelos de Archify y validador bilingüe.
- S9+: un documento normativo por PR a `docs/en|es`; si supera 400 líneas, PR encadenados con la ruta vieja como única fuente hasta el último. Incluye actualizar `migration.md`.

## S7 sin excepción (Q-X-52)
Líneas con la ruta en `8ef338a0`, sin contar `upstream/`, `docsold/` ni `odd/`. Un reemplazo cuenta doble en el diff (una baja y un alta).
- Renombres puros (`git mv`): 0 líneas.
- Referencias escritas a mano, herramientas y salida generada se cuentan juntas en el límite: no se supone que lo generado quede fuera.
- Contratos, uno de los 8 grupos por PR: generadas 77 (dispatch), 92 (patterns, system), 93 (io-ser), 120 (cell), 132 (foundation), 135 (typed-core) y 179 (typed-extended); a mano entre 0 y 5. Peor caso, unas 360 líneas de diff.
- Para eso, S7-0 agrega una lectura doble temporal y S7-R la quita; los dos se detallan abajo.
- `decisions/` y `decisions.md`: 178 líneas (69 a mano, 43 en herramientas, 61 generadas, 5 mixtas), unas 356 de diff. Margen chico.
- Resto de `inventory/`: 134 líneas (40 a mano, 35 herramientas, 58 generadas, 1 mixta).
- `unit-*`: 229 líneas (26 a mano, 36 herramientas, 8 generadas, 159 mixtas en `unit-plan.md` y `unit-decisions.md`): un PR por archivo.
- `owner-batch-02.md` 67, `implementation-order.md` 66, planes a mano y `units/` 45, `contract-map.tsv` 25, `progress.md` 20, `cycles.md` 8: PR chicos.
- Conclusión: con estas cifras no hace falta excepción. Son estimaciones: no se generó ningún diff. Cada PR mide el suyo; si uno no cabe, se detiene y pide autorización aparte con esa medición.

### Doble ruta temporal: S7-0 (alta) y S7-R (retiro)
- Orden: S7-0, después los grupos de contratos (S7a a S7h) y después S7-R. S7-R es obligatorio y S7 no se cierra hasta que se fusione.
- Ningún slice de S7 agrega herramientas, scripts, dependencias ni crates: sólo se editan archivos existentes, y los tests van en archivos existentes de `tools/package/tests/`.
- Consumidores de los contratos, a verificar en S7-0 y otra vez en S7-R:
  - `generate.py`: encabezados, `*.decisions.tsv`, declaraciones, la ruta de `contract-map.tsv` y de `units/`, y el texto de `decisions.md`.
  - `check.py`: ids de decisión, declaraciones, encabezados y citas `path:line`.
  - `reanchor.py`: reescribe las citas de los contratos (cada archivo donde lo leyó) y recorre `inventory/` para buscar archivos sin cita.
  - `contract_decisions.py` (recibe texto; su docstring cita la ruta) y `select_slices.py` (abre la ruta escrita en `contract-map.tsv`).
  - Tests: `package_sandbox.py`, `test_contract_headings.py`, `test_contract_location.py`, `test_decision_traceability.py`, `test_deferred_contract.py`, `test_select_slices.py`.
  - Citas: `skills/testing/SKILL.md` y AGENTS.md (sólo lo mergea el Owner). El script de `proposals/evidence/` es histórico y no se mantiene.
- Identidad de contrato: el id de fila de un encabezado definidor y el id de decisión de un `*.decisions.tsv`. Sobre la unión de las dos rutas, cada identidad se define una sola vez, aunque los nombres de archivo difieran; `generate.py` y `check.py` fallan si no. Hoy `check.py` sólo exige que el bloque exista.
- Ubicación ambigua: el mismo nombre de archivo en las dos rutas falla, sea `.md` o `.decisions.tsv`, aunque el contenido sea idéntico.
- RED de S7-0, con salida guardada antes de cambiar las herramientas:
  - identidad duplicada entre las dos rutas, en archivos de distinto nombre (fila y decisión);
  - mismo nombre de archivo en las dos rutas;
  - preservación: con contratos repartidos, la salida generada sólo cambia en las rutas, y en la ruta nueva siguen fallando bloque faltante, bloque doble, decisión no definida o no trazada y cita fuera de rango; `reanchor.py` también la lee.
- RED de S7-R: un contrato que quede en la ruta vieja falla, no se ignora en silencio. Las pruebas de identidad y preservación se mantienen sobre la ruta única.

## Conciliación con STR-001
- Coincide: DOC-01 (paridad y fuente única de inventarios, decisiones y evidencia) y DOC-02 (inventariar consumidores antes de mover).
- Cambia la ola 2 de `migration.md`: `inventory/README.md` y el reanclaje van a `engineering/` sin traducir.
- Cambia la ola 3: contratos, planes y generados van a `engineering/` sin versión bilingüe; `tools/package` no necesita producir dos idiomas.
- Cambian las filas "se queda" de `legal/`, datos de máquina y `shared/`, y "traducir al modificar" de los registros de trabajo.
- `migration.md` (EN y ES) sigue describiendo el plan anterior salvo la fila que cambió S1; se actualiza en un slice posterior.

## AGENTS.md: intervención del Owner
- Líneas 3 (platform-ready), 11 (evidence/pilot), 12 (upstream, reanchor), 14 (evidence), 16 a 18 (inventory, decisiones, orden, units, contract-map), 20 (planes), 21 (research).
- Líneas 22, 81, 85 (testing-policy), 72 (legal), 97 (upstream), 104 (owner-batch-02, owner-decisions).
- Regla "`owner-decisions.tsv` sólo lo edita el Owner": renombrar la ruta también es suyo.
- Cada cambio va en el mismo PR que el movimiento; esos PR los mergea el Owner.

## Riesgos
- La lectura doble de contratos es temporal (S7-0 a S7-R): no puede relajar ninguna comprobación.
- Mientras duren S4 a S8 conviven `docs/` y `engineering/`, con cada archivo en un solo sitio.
- Ramas abiertas que citen rutas viejas tendrán conflictos.
- Los conteos valen para `8ef338a0`.

## Decisiones
Resueltas por el Owner en la sesión del 2026-12-17; registro formal propuesto en `docs/owner-batch-02.md`.
- Q-X-48 (D1): aceptada, `engineering/`.
- Q-X-49 (D2): aceptada con la restricción de que es estrategia de migración.
- Q-X-50 (D3): aceptada, `engineering/legal/`.
- Q-X-51 (D4): aceptada, bilingüe y conciliada con STR-001.
- Q-X-52 (D5): excepción no aprobada; sin resolver sólo si un slice de S7 no cabe.
- Q-X-53 (D6): aceptada, `engineering/evidence/pilot/`.
- Q-X-54 (D7): aceptada, registro formal.

## Bloqueos antes de fusionar
- El Owner agrega las filas a `owner-decisions.tsv`.
- Fuera de la sesión: `generate.py` (regenera `register.tsv`, `decisions.md` y conteos) y `check.py`.
- Revisión independiente.

## Estado
- S0: sólo documentación y registro; no se movió ningún documento ni se ejecutó ningún gate.
- S1: publicado en PR #755, sin ampliar ni fusionar.

## Reconciliación con `0bbe8694` (STR-002)
- Base integrada por merge local, sin reescribir historia; Q-X-47 queda byte a byte y Q-X-48 a Q-X-54 se agregan después.
- STR-002 suma `docs/{en,es}/architecture/execution.md`: ya están en su destino, no se mueven. Los conteos del plan siguen siendo los de `8ef338a0`; cada slice de S7 vuelve a medir.
- Pendiente fuera de la sesión: filas del Owner, `generate.py`, `check.py` y medición del diff contra `0bbe8694`.
