# Platform Ready: decisiones ratificadas y definición de hitos

Registro documental de PR-01 (2026-12-15). Base certificada: `319ed2c1c610a4a2b6241dc0cb90a5f8fd02a35b`. Paquete de planificación (fuera del repositorio): `rakka-pending-2026-12-15/platform-ready/` (`ROADMAP.md` revisión 1, `decisions.tsv`, `slices.tsv`, `contract-matrix.tsv`; sumas SHA-256 en `SHA256SUMS`, verificadas). Fuente de las ratificaciones: instrucción del Owner de PR-01, 2026-12-15. Este archivo no sustituye a `docs/decisions/owner-decisions.tsv` (sólo lo edita el Owner) ni a `docs/decisions.md` (generado).

> **Sustitución parcial (STR-001 S0, 2026-12-16).** El Owner ratificó Q-X-35 a Q-X-45. Sustituyen D-PR-1, D-PR-3 y la tabla de hitos; modifican D-PR-6, y D-PR-4 y D-PR-15 se leen con los nuevos hitos. El texto de abajo se conserva literal como historial; lo vigente y la correspondencia están en la sección [Sustitución (STR-001, 2026-12-16)](#sustitución-str-001-2026-12-16). La ratificación RAT-01 (2026-12-19) redefine M1 y designa la línea base de M0: ver [Ratificación RAT-01](#ratificación-rat-01-2026-12-19).

## Decisiones ratificadas

| ID | Decisión |
|---|---|
| D-PR-1 | Se ratifican DEV-W, DEV-CQRS y PROD-1 (definiciones abajo). |
| D-PR-2 | Se autoriza el alcance de Persistence y Persistence TCK. El parche exacto de `AGENTS.md` (archivo reservado al Owner) se entrega aparte; este PR no lo modifica. No autoriza nuevos crates ni cambios de `Cargo.toml` por sí solo: cada uno requiere tarea explícita. |
| D-PR-3 | Classic primero; Typed después. |
| D-PR-4 | Se suspende el desarrollo del scheduler salvo que una dependencia demostrada de Platform Ready lo exija (S-C2-B, S-C2-B2, S-C3, S-B1/AC-DSP-001, AC-SCH-015 pasan a M5). Se conservan todos los contratos abiertos; AC-SCH-009 sigue `partial`. |
| D-PR-6 | Remote, Cluster, Sharding, IO y FSM se difieren a SCALE, condicionado a la decisión de despliegue de instancia única (ADR-0009 de Syntegrity sigue Proposed). |
| D-PR-8 | Se autoriza extender el oráculo JVM con pekko-persistence 2.0.0 cuando haga falta (persistence primero, JVM única, inmem). Stream/query/plugin y Postgres no quedan autorizados aquí. |
| D-PR-11 | Se difieren, sin quitarlos del inventario de la migración completa: journal leveldb, PersistentFSM, PersistencePluginProxy/AsyncWriteProxy y DurableState. Cambia el orden, no es una divergencia. |
| D-PR-12 | Dentro de Stream se prioriza el subconjunto que importan persistence-query, el plugin fijado y Projection; el inventario completo de Stream se escribe igual. |
| D-PR-13 | Q-MBX-1 no bloquea Stash core sobre deque no acotado. Se conserva como dependencia para la semántica de deque acotado; no se autoriza ninguna divergencia. |
| D-PR-14 | Las filas TestKit (AC-TK-001.1, AC-TK-006.2) que dependen de AC-DSP-001 se juzgan por su semántica real (precedente Q-CFG-38); el revisor independiente registra un veredicto por fila. |
| D-PR-15 | Se autoriza implementar por oleadas. Cada merge sigue exigiendo PR y SHA autorizados explícitamente. |

## Decisiones que siguen abiertas

D-PR-5 (relación con EGO), D-PR-7 (upstreams y base de datos), D-PR-9 (dependencias Rust nuevas), D-PR-10 (compatibilidad de bytes persistidos) y todas las propuestas Q-EXT-*, Q-ASK-*, Q-SCH-3/5, Q-MBX-2, Q-SER-2/7, Q-TK-3..8 y Q-EVT-2/6/12 de `decisions.tsv`: no se infiere ninguna aprobación.

## Hitos (ROADMAP §3)

Un hito cierra sólo si todas sus filas están `done` sin `Q:` abierta, con specs de Pekko portados 1:1, casos de oráculo grabados sin divergencias no aprobadas, cobertura ≥95 % por crate, gate externo de PR APROBADO sobre el SHA de integración, campañas de mutantes pedidas por el revisor en PASS (Q-X-31) y revisión independiente registrada.

| Hito | Entrega |
|---|---|
| M0 | Línea base: O-1/O-2 integrados y cadena del scheduler suspendida (cumplido en 319ed2c1; D-PR-4 registrada aquí). |
| M1 | Habilitadores: Stash, Extensions, actores temporales + ask + pipe + after, CircuitBreaker, Timers, SerializationExtension, bus de logging, TestKit core. 70 filas `M1`; las 88 filas de cierre están `done` o con veredicto "no bloqueante por significado". |
| M2 | Persistencia Classic: PersistentActor, recuperación, snapshots, SPI de journal y snapshot, InmemJournal, RecoveryPermitter, AtLeastOnceDelivery, EventAdapters; TCK JournalSpec y SnapshotStoreSpec en verde sobre inmem/local. |
| DEV-W | **Syntegrity puede empezar el lado de escritura** sobre APIs finales e inmem: M1 + M2. |
| M3 | Subconjunto de Stream y persistence-query. |
| M4 | Journal durable fijado (journal, snapshot, read journal), Projection, protobuf PersistentRepr; TCK en Postgres. |
| DEV-CQRS | **Proyecciones del lado de lectura** sobre APIs finales: M1 a M4. |
| M5 | Endurecimiento: CoordinatedShutdown, cadena AC-SCH-009/015, AC-SYS-015, toda fila core `partial`. |
| PROD-1 | **Producción, instancia única**: M1 a M5. |
| SCALE | IO, Remote, FSM, Cluster, ddata, cluster-tools, Sharding; diferido por D-PR-6. |
| TYPED | Después de M2 y sólo si D-PR-3 lo pide. |

Ninguna fila se promueve a `done` en este PR.

## Sustitución (STR-001, 2026-12-16)

Registro de STR-001 S0 (issue #746). El Owner ratificó Q-X-35 a Q-X-45 el 2026-12-16, con precisiones (texto literal en `docs/owner-batch-02.md`, sección STR-001 S0). Las secciones anteriores no se editan: quedan como historial. Las filas de `docs/decisions/owner-decisions.tsv` las escribe el Owner.

### Estado de las decisiones D-PR

| ID | Estado desde 2026-12-16 | Por |
|---|---|---|
| D-PR-1 | Sustituida: DEV-W, DEV-CQRS y PROD-1 quedan como hitos históricos | Q-X-36 |
| D-PR-2 | Vigente; el alcance de M3 la amplía a todos los módulos de Pekko 2.0.0 | Q-X-38 |
| D-PR-3 | Sustituida: cierre transitivo de dependencias; Typed obligatorio en M1 | Q-X-37 |
| D-PR-4 | Vigente; la cadena suspendida entra en el hito en cuyo cierre aparezca (M1 o M2), si no en M3 | Q-X-40 |
| D-PR-6 | Modificada: la distribución entra en M2 sólo si la producción de Syntegrity lo exige | Q-X-39 |
| D-PR-8, D-PR-11, D-PR-12, D-PR-13, D-PR-14 | Vigentes sin cambios | — |
| D-PR-15 | Vigente; se aplica a las oleadas del nuevo M1 | Q-X-40 |
| D-PR-5, D-PR-7, D-PR-9, D-PR-10 | Siguen abiertas; D-PR-5 debe resolverse antes de calcular el cierre de M1 | Q-X-42 |

Q-X-8, Q-X-11 y Q-X-12 no cambian. Q-X-10 queda ampliada por Q-X-38; Q-X-13 queda modificada por Q-X-37: las unidades y filas de `docs/unit-plan.md` siguen valiendo y el orden de sus olas deja de ser normativo.

### Hitos vigentes (Q-X-36)

| Hito | Entrega |
|---|---|
| M0 Certified Baseline | Un SHA de `feat/pekko-rust-pilot-migration` elegido por el Owner (designado: `cf7c621e`, Q-X-72), certificado con el gate PR externo y con la evidencia local conciliada. Se reutilizan certificaciones existentes del SHA y árbol exactos que satisfagan la política vigente; no se repiten, y la coincidencia de árbol sola no reutiliza la certificación de otro SHA (Q-X-41). |
| M0.1 Strategic Architecture & Planning | STR-001 a STR-006 (Q-X-42). Cada STR se abre con autorización del Owner. |
| M1 Syntegrity Platform Ready | Runtime de aplicaciones distribuido capaz de sostener Syntegrity Platform, con Typed obligatorio como API principal sobre el kernel Classic (Q-X-8, Q-X-37, Q-X-71). Alcance, cierre de dependencias y criterios: pendientes de AUD-02 a AUD-05. Sustituye a «Syntegrity Development Ready» (Q-X-36). |
| M2 Syntegrity Production Ready | El cierre de producción de Syntegrity; la distribución sólo si ese requisito la exige (Q-X-39). |
| M3 Pekko Migration Complete | Todos los módulos de Apache Pekko 2.0.0, cada uno inventariado; adaptaciones, sustituciones y exclusiones con evidencia y autorización del Owner (Q-X-38). |
| M4 Rakka Distributed Execution Platform | Ejecución durable, workflows, agentes, workers, servidor y herramientas operativas. M3 y M4 no son necesariamente secuenciales. |

Rige el criterio de cierre de la sección "Hitos" de arriba: todas las filas `done` sin `Q:` abierta, specs de Pekko portados 1:1, casos de oráculo sin divergencias no aprobadas, cobertura ≥95 % por crate, gate PR externo APROBADO sobre el SHA de integración, campañas de mutantes pedidas por el revisor en PASS (Q-X-31) y revisión independiente registrada.

### Modelo nativo de fallos en la ruta crítica de M1 (Q-X-62, 2026-12-18)

Dirección del Owner «PEKKO FIRST — RUST NATIVE». La decisión forma parte de STR-003 en M0.1 ([ADR-0002](es/adr/0002-native-failure-model.md)) y es de la ruta crítica de M1 ([plan](es/architecture/failure-migration.md)): una única refactorización coordinada de seis bloques (Q-X-69, Q-X-70), antes de Stash y del adaptador de Typed, que elimina el modelo antiguo antes del primer slice de supervisión de Typed, de M1 o de cualquier release, lo que ocurra primero. Stash (AC-MBX-016) se reanuda al integrarla.

### Correspondencia con los hitos históricos

Los identificadores de la tabla "Hitos" de arriba se citan desde ahora como PR-M0 a PR-M5, para no confundirlos con los vigentes.

| Histórico | Pasa a |
|---|---|
| PR-M0 (cumplido en `319ed2c1`) | Historial; M0 se certifica de nuevo según Q-X-41 |
| PR-M1, PR-M2 (DEV-W), PR-M3, PR-M4 (DEV-CQRS) | M1, en la medida en que C(R) los incluya; el resto, M3 |
| PR-M5 (PROD-1) | M2, si está en el cierre de producción; el resto, M3 |
| SCALE | M2 si la producción de Syntegrity lo exige (Q-X-39); si no, M3 o M4 |
| TYPED | M1 (Typed es obligatorio en M1, Q-X-37); lo que quede fuera de C(R), M3 |

Las notas del inventario que citan D-PR-4 (AC-SCH-009) o D-PR-13 (AC-MBX-016) siguen siendo correctas y se leen con esta tabla.

## Ratificación RAT-01 (2026-12-19)

El Owner ratificó Q-X-71 a Q-X-76 tras AUD-01R (texto literal en `docs/owner-batch-02.md`, sección RAT-01). Las secciones anteriores no se editan, salvo la tabla de hitos vigentes (M0 y M1). El Owner registró las seis decisiones como `accepted` en `owner-decisions.tsv` el 2026-12-19.

### M1 (Q-X-71)

- **Antes (Q-X-36):** «M1 Syntegrity Development Ready»: cierre transitivo C(R) de lo que Syntegrity usa para desarrollar; la distribución sólo en M2 y sólo si la producción la exige (Q-X-39).
- **Ahora:** «M1 Syntegrity Platform Ready», que incluye un runtime de aplicaciones distribuido. Sustituye únicamente la definición de M1 de Q-X-36 y la cláusula de Q-X-39 que dejaba la distribución fuera de M1.
- **Se conserva:** Pekko First, Apache Pekko 2.0.0 como referencia de comportamiento, implementación nativa en Rust, Typed obligatorio (Q-X-37), migración completa como objetivo de largo plazo (Q-X-38) y la autorización del Owner para toda divergencia.
- **No ratificado:** el cierre exacto de dependencias, los límites de módulo, la secuencia, los hitos intermedios y los criterios de aceptación. Los determinan AUD-02, AUD-02R, AUD-03, AUD-04 y AUD-05. Ningún módulo distribuido de Pekko pasa a ser obligatorio por esta decisión.
- **Conciliación pendiente (no se redefine M2, M3 ni M4):** la cláusula de distribución de M2, la fila SCALE y las de PR-M3 a PR-M5 de la correspondencia histórica, y el solapamiento entre M1, M3 y M4.
- **Siguen abiertas, sin inferir aprobación:** D-PR-5, D-PR-7, D-PR-9, D-PR-10, Q-X-57 y ADX-001. D-PR-11 (incluido DurableState) sigue vigente sin cambios. Nota (2026-12-21): Q-X-57 quedó aceptada exclusivamente respecto del principio de independencia del almacenamiento; las declaraciones de proveedor siguen pendientes. La mención anterior de Q-X-57 como abierta se conserva como historia.

### M0 Certified Baseline (Q-X-72)

- **Designado:** `cf7c621ef3778d8b95c873fc78fa0736fd1c054f`, árbol `19000202a1aebd92b0f6e18da3f5de467b658281`, rama `slice/str-003-native-failure`, ancestro de la rama de integración.
- **SHA auditado (distinto):** `6c8d93bdaa378b96ef2c5eeac9de14d762d8a888`, merge de #766. Tiene el mismo árbol, pero no tiene gate propio y no hereda la certificación (Q-X-41).
- **Evidencia verificada contra los registros primarios:** gate externo APPROVED, 9/9, 441 s (`state.json` sha256 `92b0bf4a…`); 1561 tests pasados, 0 fallidos, 2 ignorados; replay 3828/3828 aplicables, 3 no aplicables, 8 diferencias aprobadas, 0 divergencias; cobertura de líneas 98,05 %; campaña incremental de mutantes 4/4 detectados, PASS (no certifica toda la refactorización STR-003); revisión independiente APPROVED (0 bloqueantes, 0 mayores, 8 menores).
- **No declarado:** el cumplimiento de otros criterios de M0 sin evidencia.

### Gobierno del backlog (Q-X-73)

- **Fuente de verdad técnica:** inventarios de contratos, especificaciones de comportamiento, registros de decisiones (arquitectura y Owner), matrices de paridad, evidencia de oráculo, de certificación y de revisión independiente.
- **Gestión operativa (GitHub):** hitos, troncales, épicas, issues, relaciones padre-hijo, dependencias, PR y avance.
- Un PR mergeado o un issue cerrado no completan un contrato; la cobertura no mide completitud funcional. La conciliación del backlog es de STR-006, tras la investigación y la planificación.

## D-PR-10 respondida (2026-12-20)

D-PR-10 queda respondida por Q-X-78; texto literal del Owner en docs/owner-batch-02.md, sección AUD-03C. Las menciones anteriores de D-PR-10 como abierta se conservan como historia.
