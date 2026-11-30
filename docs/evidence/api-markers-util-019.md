# AC-UTIL-019 — revisión de la API pública de `rakka-actor` contra los marcadores de Pekko 2.0.0

Rutas de Pekko relativas a `upstream/pekko/actor/src/main/scala/org/apache/pekko/` (`java:` → `.../src/main/java/org/apache/pekko/`).
La correspondencia aplicada es la del bloque del contrato (`docs/inventory/contracts/classic-foundation.md`, Q-UTIL-20 (a)).

## Tabla de elementos marcados o con tratamiento justificado

[`api-markers-util-019.tsv`](api-markers-util-019.tsv): una fila por declaración, con su marca, cita y tratamiento. `tools/package/check.py`
(`tools/package/api_markers.py`) falla si las fuentes dejan de cumplirla.

| Tratamiento | Regla | Qué exige el check |
|---|---|---|
| `hidden` | INTERNAL API / `@InternalApi` / `@InternalStableApi` / `private[pekko]` | `#[doc(hidden)]`. Siguen siendo `pub`: no se estrecha nada, porque `examples/classic-parity` y `tests/` (crates aparte) usan varios |
| `closed` | `@DoNotInherit` | `pub struct` o `pub enum`: ningún usuario puede extenderlo, así que no hace falta un trait sellado |
| `may-change` | `@ApiMayChange` | la documentación dice `May change` |
| `public` | casos límite que se dejan documentados | sin `#[doc(hidden)]` |

Tres filas `hidden` son costuras propias de rakka, sin marca ni miembro público en Pekko: `config::check_pekko_version`,
`config::normalize_extension_name` y `BoundedBlockingQueue::with_listener`.

Casos `public` que no son una traducción directa de la marca:

- `Mailboxes`, `Deployer`/`DeployerError`: la clase es `private[pekko]` pero Pekko la entrega por un miembro público (`ActorSystem.mailboxes`,
  `ActorRefProvider.deployer`); en rakka son los campos públicos `Settings::mailboxes` y `Settings::deployer`, la única forma de registrar
  mailboxes y despliegues desde código. Ocultarlas quitaría de la documentación una configuración que el usuario necesita.
- `ActorSystem::guardian`/`system_guardian`: `ActorRefProvider.guardian` protegido es INTERNAL API (`actor/ActorRefProvider.scala:213-218`),
  pero los de `ExtendedActorSystem` son públicos; rakka funde `ExtendedActorSystem` en `ActorSystem`.
- `NanoTimeTokenBucket` y `ByteStringInputStream`: alias públicos de un tipo interno. Los métodos del tipo interno siguen siendo invocables
  pero rustdoc ya no los lista; el comentario del alias los nombra.
- `always_increasing_clock()`: público (`val AlwaysIncreasingClock: WallClock`), devuelve el tipo oculto `AlwaysIncreasingClock`; se usa a través de `WallClock`.

## Elementos públicos sin marca en Pekko (documentados, sin cambios)

| rakka | Fuente de Pekko |
|---|---|
| `Done`, `NotUsed`, `PekkoException`, `ConfigurationException` | `Done.scala:28`, `NotUsed.scala:29`, `PekkoException.scala:20,41` |
| `pekko_version::{CURRENT, require, RequireError, UnsupportedPekkoVersion}` | `PekkoVersion.scala:19-33` |
| `actor::{ActorRef, Address, ActorPath}`, `is_valid_path_element`, `validate_path_element`, `relative_actor_path_elements` | `actor/ActorRef.scala:116`, `actor/Address.scala:38,171`, `actor/ActorPath.scala:109-145,200` |
| `actor::{Deploy, Scope, RouterConfig, NO_DISPATCHER_GIVEN, NO_MAILBOX_GIVEN}` | `actor/Deployer.scala:28-68,173` |
| errores: `ActorError`, `ChildError`, `ErrorClass`, `FromStringError`, `CreateError`, `ConfigurationError`, `AddressParseError`, `IllegalArgumentError`, `IllegalStateError`, `InvalidActorNameError`, `MalformedUrlError`, `NumberFormatError`, `UnsupportedOperationError`, `fault::{Throwable, throw}` | excepciones públicas (`actor/Actor.scala:171-275`) y representación en Rust de las de la JVM |
| `props::{Actor, ActorContext, Props, AnyMessage, default_pre_restart}`, `PoisonPill`, `Kill`, `Identify`, `ActorIdentity`, `ReceiveTimeout` | `actor/Actor.scala:47-153`, `actor/ActorCell.scala:57`, `actor/Props.scala:123` |
| `scheduler::{Scheduler, Cancellable}`, `selection::ActorSelection` | `actor/Scheduler.scala:59,449`, `actor/ActorSelection.scala:39` |
| `supervision::{SupervisorStrategy, OneForOneStrategy, AllForOneStrategy, Directive, Decider, default_decider, SupervisorStrategies}` | `actor/FaultHandling.scala:94-122,322,467,582` |
| `system::{ActorSystem, Settings, Promise, TerminationFuture}` | `actor/ActorSystem.scala:529`; `Promise`/`TerminationFuture` representan `Future[Terminated]` |
| `config::{Config, ConfigValue, ConfigError, ConfigErrorKind, ValueType, Number, Resources, ACTOR_REFERENCE_CONF}` | representación de la biblioteca Config 1.4.9 (pública) |
| `config::{Settings, SettingsError, SuspendDuration, CreateError}` | `actor/ActorSystem.scala:387` |
| `config::{BootstrapSetup, ActorSystemSetup, Setup, ProviderSelection}` | `actor/ActorSystem.scala:106,160`, `actor/setup/ActorSystemSetup.scala:30-64` (sólo los constructores son internos; en rakka se usan las fábricas) |
| `config::{FactoryRegistry, ClassNotFoundError}` | `actor/DynamicAccess.scala:32` |
| `dispatch::Terminated`, `message_queue::{Envelope, MessageQueue, MailboxType, UnboundedMailbox}` | `actor/Actor.scala:125`, `dispatch/AbstractDispatcher.scala:35`, `dispatch/Mailbox.scala:376,668,677` |
| `SingleConsumerOnlyUnboundedMailbox`, `NonBlockingBoundedMailbox`, `NegativeCapacity`, `UnboundedDequeBasedMailbox`, `DequeBasedMessageQueue`, `MessageQueueSemantics`, `ProducedQueue` | `dispatch/Mailbox.scala:533-618,699,714,851` |
| `event::{EventStream, Channel, DeadLetter, UnhandledMessage, ErrorEvent, WarningEvent, DebugEvent}` | `event/EventStream.scala:34`, `actor/ActorRef.scala:564`, `actor/Actor.scala:297`, `event/Logging.scala:823,876,937` |
| `util::{Timeout, TimeUnit, PekkoDuration, Version, VersionError, JavaUuid, compare_uuid, pekko_compare_uuid}` | `util/Timeout.scala:23`, `util/Version.scala:46`, `util/UUIDComparator.scala:24`; `TimeUnit` y `Duration` son tipos públicos de la JVM y Scala |
| `bounded_blocking_queue::{BoundedBlockingQueue, BackingQueue, QueueElement, QueueIterator, IteratorRemoveError}` | `util/BoundedBlockingQueue.scala:27` |
| `byte_string::{ByteString, ByteStringBuilder, ByteIterator, ByteIteratorInputStream, Charset, ByteStringError}` | `util/ByteString.scala:33,2190,3208`, `scala-2.13` `util/ByteIterator.scala:481` |
| `hash_code::{hash, HashContribution, SEED}`, `helpers::{base64, base64_append, to_root_lower_case, IS_WINDOWS, compare_identity_hash, identity_hash_comparator, current_time_millis_to_utc_string, timestamp_at_utc_offset, Requiring}` | `util/HashCode.scala:33`, `util/Helpers.scala:40` |
| `index::{Index, ConcurrentMultiMap}`, `line_numbers::{LineNumbersResult, closure_origin, pretty_name}` | `util/Index.scala:27,205`, `util/LineNumbers.scala:32-44` |
| `message_buffer::{MessageBuffer, MessageBufferMap, Dropped}` | `util/MessageBuffer.scala:24,184` |
| `stable_priority_queue::{StablePriorityQueue, StablePriorityBlockingQueue}`, `switch::Switch`, `typed_multi_map::{TypedMultiMap, TypedKey}` | `util/StablePriorityQueue.scala:72,83`, `util/LockUtil.scala:21`, `util/TypedMultiMap.scala:41` |

Marcas de Pekko sin elemento público en rakka (nada que aplicar): `Actor.around*`, `InternalActorRef` y demás referencias internas,
`ActorSystem.uid/finalTerminate/isTerminating`, `Props.producer/newActor`, mensajes de `ActorSelection` y de sistema salvo `Failed`,
internos de `ByteString`, `AbstractDispatcher`, `EventStream` y `Logging`; `@DoNotInherit` de `AllDeadLetters`, `ActorRefProvider`,
`Status`, `LogEvent`, `LogMarker` y `CompactByteString` (sin portar); `@ApiMayChange` de `AffinityPool` (sin portar).
La lista no es exhaustiva (I1 de `api-review-util-019.md`): omite, entre otras, `@DoNotInherit` de `Dispatchers`,
`ClassicActorSystemProvider`, `ClassicActorContextProvider`, `ReflectiveDynamicAccess`, `TimerScheduler` y `FSM.Reason`, y
`@InternalStableApi` de `OptionVal`/`OptionalUtil`; la revisión no halló ningún tipo público de rakka que deba cambiar por ellas.

## Evidencia

- **RED** (`python3.12 -m unittest discover -s tools/package/tests -p test_api_markers.py`, antes de tocar `crates/`): 7 tests, 1 fallo,
  `test_the_repository_declares_every_recorded_marker`; primer elemento `util/mod.rs: `pub mod clock;` is hidden but is not #[doc(hidden)]`;
  `check.py` daba 41 `FAIL api-markers`. **GREEN** tras los atributos: 7 tests, OK.
- **`cargo doc -p rakka-actor --no-deps`**, elementos en `all.html`: antes 216 (98 structs, 27 enums, 18 traits, 49 funciones, 10 alias,
  14 constantes), después 148 (77, 24, 12, 22, 7, 6), cifras de #541. Después #543 añadió el enum público `AddressParseError`
  (149, 25 enums) y la revisión ocultó dos funciones (L2): hoy 147 (77, 25, 12, 20, 7, 6). Los 2 avisos de rustdoc (`scheduler`, `supervision`) ya existían.
- Ningún elemento cambia de visibilidad ni de comportamiento: sólo atributos y comentarios. Sin mutantes nuevos (no hay conducta nueva).
- **RED de L2** (2026-11-29, filas nuevas en la tabla, sin tocar `crates/`): `test_api_markers.py`, 7 tests, 1 fallo:
  `config/mod.rs: `pub fn check_pekko_version(` is hidden but is not #[doc(hidden)]` y la análoga de `normalize_extension_name`.
  **GREEN** con los dos `#[doc(hidden)]`: 7 tests, OK. La fila de `with_listener` (L4) ya pasaba: ya llevaba el atributo.
- Cambio de API: las dos funciones siguen siendo `pub` y no cambian de firma; dejan de aparecer en la documentación. No hay
  consumidores fuera del crate.

## Matriz de trazabilidad

| Cláusula del contrato | Dónde queda | Evidencia |
|---|---|---|
| Cuatro marcas, `@Target` y retención `CLASS` (A1, no afirmada) | tabla de correspondencia del contrato | lectura de `java:annotation/*.java` |
| Sin efecto en ejecución | los marcadores son atributos de documentación | sólo cambian atributos y comentarios; `cargo test -p rakka-actor` |
| La frontera pública/interna es explícita y se ve en la documentación (`@InternalApi`, `@InternalStableApi`) | filas `hidden` y `public` | check y su test; conteo de `cargo doc` |
| `@DoNotInherit` no se puede extender | filas `closed` | check; los 12 traits públicos no corresponden a ningún tipo `@DoNotInherit` |
| `@ApiMayChange` documentado | fila `may-change` | check |
| Revisión de la API pública con `cargo doc` | este documento | revisión del implementador y [revisión independiente](api-review-util-019.md) (2026-11-29, sobre `a726e62e`, posterior al merge de #541). La revisión por el Owner que el contrato prevé al cerrar cada crate no se ha hecho: el crate no está cerrado |
| Compatibilidad (`cargo semver-checks`, en lugar de MiMa) | AC-UTIL-021 | no es una dependencia declarada (la fila declara `-`): la compatibilidad pertenece a AC-UTIL-021 y entra en los gates con el primer release (AGENTS.md; Q-X-25: ninguna cláusula de 019 la necesita) |

Límite conocido: el check vigila las declaraciones listadas; un elemento público nuevo no entra solo en la tabla.

## Límites del control `tools/package/api_markers.py`

Sólo mira las declaraciones listadas en la tabla. Además de un elemento nuevo que no esté en ella, no detecta: una fila
borrada o la tabla vacía; un `hidden` reetiquetado como `public` y sin atributo; un elemento público ocultado por el
módulo que lo contiene, por `#![doc(hidden)]`, `cfg_attr` o una variante como `#[doc(hidden, ...)]`. La rama de
tratamiento desconocido no tiene test. `Terminated` tiene campos públicos y se puede construir fuera del crate, cuando en
Pekko su constructor es `private[pekko]`: es anterior a este slice y queda anotado.
