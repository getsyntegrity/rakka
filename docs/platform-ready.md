# Platform Ready: decisiones ratificadas y definición de hitos

Registro documental de PR-01 (2026-12-15). Base certificada: `319ed2c1c610a4a2b6241dc0cb90a5f8fd02a35b`. Paquete de planificación (fuera del repositorio): `rakka-pending-2026-12-15/platform-ready/` (`ROADMAP.md` revisión 1, `decisions.tsv`, `slices.tsv`, `contract-matrix.tsv`; sumas SHA-256 en `SHA256SUMS`, verificadas). Fuente de las ratificaciones: instrucción del Owner de PR-01, 2026-12-15. Este archivo no sustituye a `docs/decisions/owner-decisions.tsv` (sólo lo edita el Owner) ni a `docs/decisions.md` (generado).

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
