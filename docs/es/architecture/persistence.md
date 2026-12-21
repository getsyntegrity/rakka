# STR-004.A — Arquitectura de persistencia independiente del almacenamiento
Estado: propuesta (Q-X-57); aceptada el 2026-12-21 exclusivamente respecto del principio de independencia del almacenamiento, con las declaraciones particulares de proveedores separadas y pendientes; sólo documentación. Cubre la parte de interfaces de almacenamiento de STR-004 y no abre ningún otro tema de STR-004 (Q-X-42). No se autoriza ninguna implementación, crate ni cambio de runtime.

## Principio
Rakka y Syntegrity Platform pueden cambiar de proveedor de persistencia sin cambiar el kernel ni el comportamiento de dominio, siempre que el nuevo proveedor conserve las mismas garantías contractuales. Pekko First (Q-X-11): los contratos son los de Apache Pekko 2.0.0; Rakka no añade abstracciones propias. La persistencia está fuera del inventario actual (Q-X-10) y dentro del alcance de evaluación de M3 (Q-X-38).

- El kernel y el runtime de persistencia dependen sólo de los contratos de abajo, nunca de un motor de base de datos.
- Contratos, garantías semánticas e implementaciones de proveedor están separados: un contrato nombra operaciones, las garantías dicen qué prometen y un adaptador de proveedor cumple esas promesas para un motor.
- Journal, Snapshot Store, Persistence Query y Durable State siguen siendo contratos separados, como en upstream.
- Los tipos, errores, offsets más allá del contrato y capacidades extra de un proveedor no aparecen en los contratos comunes.
- PostgreSQL, Oracle, RocksDB y una futura base de datos orientada a actores son ilustraciones, no compromisos; no hay proveedor elegido (ARC-001 mantiene el almacenamiento durable sin decidir).
- El reemplazo transparente sólo se promete entre proveedores con las mismas garantías declaradas.

## Contratos de upstream
Las rutas son relativas a `upstream/pekko` (v2.0.0); `P/` abrevia `persistence/src/main/scala/org/apache/pekko/persistence/` y `Q/`, `persistence-query/src/main/scala/org/apache/pekko/persistence/query/`.

| Contrato | API del plugin | Garantías que un proveedor debe conservar | Fuente |
|---|---|---|---|
| Journal | `asyncWriteMessages`, `asyncDeleteMessagesTo`, `asyncReplayMessages`, `asyncReadHighestSequenceNr` | Cada `AtomicWrite` se guarda entero o nada, o se rechaza con `UnsupportedOperationException`; éxito sólo cuando los eventos son visibles para el replay; la incertidumbre es un fallo; un rechazo nunca es un problema de conexión; orden por `persistenceId`; el número de secuencia más alto nunca baja; los eventos borrados se reproducen marcados como borrados | `P/journal/AsyncWriteJournal.scala:443-520`, `P/journal/AsyncRecovery.scala:24-81` |
| Snapshot Store | `loadAsync`, `saveAsync`, `deleteAsync` | Un snapshot que no se puede cargar hace fallar la carga en vez de devolver ninguno, porque los eventos anteriores pueden estar borrados | `P/snapshot/SnapshotStore.scala:137-181` |
| Durable State | `getObject`, `upsertObject`, `deleteObject` | Cada valor lleva una revisión; un borrado con una revisión inesperada falla | `P/state/scaladsl/DurableStateStore.scala:31`, `P/state/scaladsl/DurableStateUpdateStore.scala:29-63` |
| Persistence Query | `ReadJournalProvider` y traits de consulta opcionales | Las consultas son opcionales por plugin; el significado y el orden de `Offset` son del plugin y deben documentarse; un reinicio puede repetir eventos pero no perderlos | `Q/ReadJournalProvider.scala:17-40`, `Q/scaladsl/EventsByTagQuery.scala:24-56` |
| Selección del plugin | Id de plugin con las claves `class` y `plugin-dispatcher` | El proveedor se elige por configuración, no por código | `P/Persistence.scala:362-409`, `P/state/DurableStateStoreRegistry.scala:80-105`, `Q/PersistenceQuery.scala:61-68` |

## Límites y dirección de dependencias
- El comportamiento de dominio (actores persistentes) llama al runtime de persistencia: persistir, recuperar, snapshot.
- El runtime de persistencia orquesta escrituras y recuperación sobre el kernel de actores y llama sólo a los contratos.
- Los adaptadores de proveedor implementan contratos y dependen de ellos; nada del kernel ni del runtime depende de un adaptador.
- Un proveedor puede implementar un subconjunto (por ejemplo sólo Journal y Snapshot Store) y lo declara.

## Flujos de escritura y recuperación
- Escritura: `persist` arma un `AtomicWrite`; el runtime envía `WriteMessages` (`P/Eventsourced.scala:371`); el journal llama a `asyncWriteMessages` (`P/journal/AsyncWriteJournal.scala:258`). El éxito ejecuta el handler; un rechazo se registra y el actor sigue; un fallo detiene el actor (`P/Eventsourced.scala:180-214`, `:881-901`).
- Recuperación: cargar el último snapshot (`P/Eventsourced.scala:250`), leer el número de secuencia más alto (`P/journal/AsyncWriteJournal.scala:219`), reproducir desde el snapshot en adelante (`P/Eventsourced.scala:693`, `P/journal/AsyncWriteJournal.scala:182`).
- Los flujos son idénticos para todo proveedor; sólo cambia el adaptador detrás de cada contrato.

## Futura base de datos orientada a actores
Entraría como un proveedor más: un adaptador que implementa los contratos que declara, sin cambios en el kernel ni en el dominio. Las capacidades que los contratos no tienen, como ejecutar lógica junto a los datos, quedan como propias del motor; exponerlas requiere un análisis Pekko First y una decisión nueva del Owner. Aquí no se diseña ni se autoriza nada sobre esa base de datos.

## Conformidad de proveedores
Un proveedor es conforme cuando pasa el port a Rust del spec del TCK de Pekko de cada contrato que declara: `JournalSpec` (`persistence-tck/src/main/scala/org/apache/pekko/persistence/journal/JournalSpec.scala:54`), `SnapshotStoreSpec` (`.../snapshot/SnapshotStoreSpec.scala:51`) y `DurableStateStoreSpec` (`.../state/DurableStateStoreSpec.scala:55`), más el oráculo diferencial cuando aplique (Q-X-12). Además documenta: si admite escrituras atómicas de varios eventos, el significado y el orden de sus offsets, las consultas opcionales que admite y su comportamiento de borrado. Esos ports todavía no existen.

## Intercambiabilidad, migración y transacciones
| Aspecto | Significado | Qué dan los contratos |
|---|---|---|
| Intercambiabilidad | Elegir por configuración otro proveedor conforme | El mismo comportamiento de kernel y dominio cuando las garantías declaradas son iguales; los datos existentes no se mueven |
| Migración de datos | Copiar eventos, snapshots y estado entre proveedores | No está cubierta: es una operación aparte y explícita que debe conservar ids, números de secuencia, marcas de borrado, revisiones, tags y bytes serializados; los offsets no se trasladan, así que las proyecciones reinician o necesitan un mapeo explícito |
| Transacciones | Atomicidad entre varias escrituras | Sólo un `AtomicWrite` de un `persistenceId` y un upsert; nada entre ids, entre Journal y Snapshot Store ni con sistemas externos |

Cuando las garantías difieren (sin escrituras atómicas de varios eventos, offsets por timestamp en vez de secuenciales, menos consultas), el reemplazo no es transparente y requiere su propio análisis. El código que depende de una transacción del proveedor no es portable. Los efectos externos requieren idempotencia o reconciliación; no se promete exactly-once de forma general.

## Diagramas
Modelos de Archify en `docs/shared/architecture/models`: ARC-003 contexto del sistema; ARC-004 límites del kernel y de los contratos; ARC-005 adaptadores de proveedor y dirección de dependencias. Los diagramas de los flujos de escritura y recuperación, de la futura base de datos orientada a actores y de los límites de conformidad y migración llegan en un slice aparte, por el límite de 400 líneas.

## No objetivos
Firmas de traits en Rust, elección del runtime async (ADX-001), crates nuevos, una implementación de proveedor, una base de datos de actores y la compatibilidad de bytes persistidos.

## Referencias
[Principios](principles.md), [ejecución](execution.md), [decisiones](../../decisions.md), [upstream](../../upstream.md).
