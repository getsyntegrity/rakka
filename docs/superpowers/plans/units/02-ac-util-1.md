# Spec 02 — AC-UTIL (1/1)

**Estado:** pendiente de decisiones propuestas. **Filas:** 24. **Tareas:** 4 (máximo 5). **Ejecutar con:** `superpowers:test-driven-development` por comportamiento y `superpowers:verification-before-completion` al cerrar.

## Alcance y exclusiones

Entra: las filas listadas en la tabla de trazabilidad (inventario `docs/inventory/actor-classic.tsv`). Exclusiones: ninguna fila se excluye; lo que no figura acá pertenece a otra spec (ver `docs/implementation-order.md`). Una exclusión sólo puede venir de una autorización explícita del Owner registrada en `docs/decisions.md`.

Filas ya `done` en esta unidad (no se reabren): AC-UTIL-002.1, AC-UTIL-002.2, AC-UTIL-002.3, AC-UTIL-003.1, AC-UTIL-003.2, AC-UTIL-004.3, AC-UTIL-005.1, AC-UTIL-005.2, AC-UTIL-006.2, AC-UTIL-006.7, AC-UTIL-007, AC-UTIL-009, AC-UTIL-010, AC-UTIL-011, AC-UTIL-012, AC-UTIL-014, AC-UTIL-015.1, AC-UTIL-015.2, AC-UTIL-016.4, AC-UTIL-016.5, AC-UTIL-016.6, AC-UTIL-016.7, AC-UTIL-016.8, AC-UTIL-016.12, AC-UTIL-016.13, AC-UTIL-016.14, AC-UTIL-016.15, AC-UTIL-016.16, AC-UTIL-016.17, AC-UTIL-017.1, AC-UTIL-017.2, AC-UTIL-017.3, AC-UTIL-017.4, AC-UTIL-017.5, AC-UTIL-023, AC-UTIL-024, AC-UTIL-026, AC-UTIL-028.

Filas cerradas sin implementación propia por decisión del Owner (`done`, pero no implementadas; no se reabren): AC-UTIL-016.1, AC-UTIL-016.2, AC-UTIL-016.18, AC-UTIL-018.1, AC-UTIL-018.2, AC-UTIL-018.3, AC-UTIL-019.

## Prerrequisitos

- Spec 03 `AC-CFG-1` (`03-ac-cfg-1.md`), por las filas AC-CFG-001, AC-CFG-007, AC-CFG-016, AC-CFG-017.1, AC-CFG-017.2, AC-CFG-017.3, AC-CFG-017.4, AC-CFG-017.5, AC-CFG-017.6, AC-CFG-017.7. **(dependencia hacia adelante: aplicar la regla de costura de `units/README.md`)**
- Spec 19 `AC-SER-1` (`19-ac-ser-1.md`), por las filas AC-SER-004.1, AC-SER-004.2. **(dependencia hacia adelante: aplicar la regla de costura de `units/README.md`)**
- Spec 08 `AC-EVT-1` (`08-ac-evt-1.md`), por las filas AC-EVT-003. **(dependencia hacia adelante: aplicar la regla de costura de `units/README.md`)**
- Spec 05 `AC-MBX-1` (`05-ac-mbx-1.md`), por las filas AC-MBX-010. **(dependencia hacia adelante: aplicar la regla de costura de `units/README.md`)**
- Spec 14 `AC-EXT-1` (`14-ac-ext-1.md`), por las filas AC-EXT-001.1. **(dependencia hacia adelante: aplicar la regla de costura de `units/README.md`)**
- Spec 07 `AC-SCH-1` (`07-ac-sch-1.md`), por las filas AC-SCH-008.3. **(dependencia hacia adelante: aplicar la regla de costura de `units/README.md`)**

Decisiones:

- Bloqueantes: ninguna.
- Propuestas aún sin decisión del Owner: `Q-UTIL-18`, `Q-UTIL-19`, `Q-UTIL-22`, `Q-UTIL-23`, `Q-UTIL-24`, `Q-UTIL-26`, `Q-UTIL-31`, `Q-UTIL-32`, `Q-UTIL-33`.
- Regla: una fila con decisión abierta se implementa hasta donde el contrato no depende de ella y queda `partial`; nunca se cierra sobre una recomendación no aceptada.

## Estrategia de oráculo y procedencia

casos rust-anything contra Pekko 2.0.0 (JDK 17): `oracle/` (comando `util-core-case`) y `cases/oracle-util-core.jsonl`. Todo golden lleva en su cabecera la fuente exacta (jars con SHA-1 verificado, o commit de Pekko) y el hash del script, como los goldens existentes.

## Tareas

### Tarea 1: Timeout (duración para ask/resolveOne) (+5 filas)

Filas: AC-UTIL-001, AC-UTIL-002.4, AC-UTIL-002.5, AC-UTIL-004.1, AC-UTIL-004.2, AC-UTIL-006.1. Contratos y aserciones: `docs/inventory/contracts/classic-foundation.md` (bloque de cada fila; sección **Aserciones**).

1. **RED:** por cada aserción `A#` de las filas, escribir el test que la expresa con la interfaz pública y observar que falla por la razón correcta; guardar comando y salida del fallo en la descripción del PR.
2. **GREEN:** el mínimo código de producción que lo hace pasar; guardar la salida verde.
3. **REFACTOR:** con los tests en verde; sin cambiar comportamiento.
4. Cada archivo Rust que traduzca un archivo de Pekko lleva el encabezado de `docs/upstream.md`.

### Tarea 2: ByteStringBuilder (append de primitivos con byte order, putBytes, result) (+5 filas)

Filas: AC-UTIL-006.3, AC-UTIL-006.4, AC-UTIL-006.5, AC-UTIL-006.8, AC-UTIL-006.6, AC-UTIL-008. Contratos y aserciones: `docs/inventory/contracts/classic-foundation.md` (bloque de cada fila; sección **Aserciones**).

1. **RED:** por cada aserción `A#` de las filas, escribir el test que la expresa con la interfaz pública y observar que falla por la razón correcta; guardar comando y salida del fallo en la descripción del PR.
2. **GREEN:** el mínimo código de producción que lo hace pasar; guardar la salida verde.
3. **REFACTOR:** con los tests en verde; sin cambiar comportamiento.
4. Cada archivo Rust que traduzca un archivo de Pekko lleva el encabezado de `docs/upstream.md`.

### Tarea 3: StablePriorityQueue / PriorityQueueStabilizer (+5 filas)

Filas: AC-UTIL-013, AC-UTIL-016.3, AC-UTIL-016.9, AC-UTIL-016.10, AC-UTIL-016.11, AC-UTIL-018.4. Contratos y aserciones: `docs/inventory/contracts/classic-foundation.md` (bloque de cada fila; sección **Aserciones**).

1. **RED:** por cada aserción `A#` de las filas, escribir el test que la expresa con la interfaz pública y observar que falla por la razón correcta; guardar comando y salida del fallo en la descripción del PR.
2. **GREEN:** el mínimo código de producción que lo hace pasar; guardar la salida verde.
3. **REFACTOR:** con los tests en verde; sin cambiar comportamiento.
4. Cada archivo Rust que traduzca un archivo de Pekko lleva el encabezado de `docs/upstream.md`.

### Tarea 4: ScalaBatchable (marca de ejecución por lotes en 2.12/2.13/3) (+5 filas)

Filas: AC-UTIL-018.5, AC-UTIL-020, AC-UTIL-021, AC-UTIL-022, AC-UTIL-025, AC-UTIL-027. Contratos y aserciones: `docs/inventory/contracts/classic-foundation.md` (bloque de cada fila; sección **Aserciones**).

1. **RED:** por cada aserción `A#` de las filas, escribir el test que la expresa con la interfaz pública y observar que falla por la razón correcta; guardar comando y salida del fallo en la descripción del PR.
2. **GREEN:** el mínimo código de producción que lo hace pasar; guardar la salida verde.
3. **REFACTOR:** con los tests en verde; sin cambiar comportamiento.
4. Cada archivo Rust que traduzca un archivo de Pekko lleva el encabezado de `docs/upstream.md`.

## Trazabilidad contrato → aserción → validación

| Fila | Comportamiento | Equivalente Rust propuesto | Validación (fuente) | Decisiones |
|---|---|---|---|---|
| AC-UTIL-001 | Timeout (duración para ask/resolveOne) | `pub struct Timeout(i64)` Copy: nanosegundos con signo, invariante único \|nanos\| <=… | actor-tests/src/test/scala/org/apache/pekko/actor/ActorTimeoutSpec.scala:34-45… | Q-UTIL-1, Q-UTIL-2, Q-UTIL-29, Q-UTIL-30 |
| AC-UTIL-002.4 | ConfigOps.getMillisDuration / getNanosDuration | `Config::get_millis_duration(path) -> Result<Duration, ConfigError>` y… | derivada del código (ver bloque de contrato) | Q-CFG-4, Q-UTIL-1, Q-X-1, Q-X-9 |
| AC-UTIL-002.5 | ConfigOps.renderWithRedactions (toString de Settings con datos sensibles… | `Config::render_with_redactions(&self) -> String` | derivada del código (ver bloque de contrato) | Q-CFG-15, Q-CFG-30, Q-CFG-37, Q-CFG-39, Q-CFG-4 |
| AC-UTIL-004.1 | PekkoException (excepción base) | `struct PekkoException { message, cause: Option<Arc<dyn Error+Send+Sync>> }` | actor-tests/src/test/scala/org/apache/pekko/PekkoExceptionSpec.scala:32-44 | Q-UTIL-17, Q-UTIL-3, Q-UTIL-32, Q-X-9 |
| AC-UTIL-004.2 | ConfigurationException | `struct ConfigurationException` (tipo separado) con `From` a PekkoException si hace falta | derivada del código (ver bloque de contrato) | Q-UTIL-17, Q-UTIL-3, Q-UTIL-32, Q-UTIL-4, Q-X-9 |
| AC-UTIL-006.1 | ByteString inmutable (ByteString1C, ByteString1, ByteStrings; factories,… | `rakka_actor::util::byte_string::ByteString` (newtype sobre `bytes::Bytes`):… | actor-tests/src/test/scala/org/apache/pekko/util/ByteStringSpec.scala:372-696 ;… | Q-UTIL-12, Q-UTIL-14, Q-UTIL-23, Q-UTIL-8 |
| AC-UTIL-006.3 | ByteStringBuilder (append de primitivos con byte order, putBytes, result) | `ByteStringBuilder`: `put_byte/short/int/long/long_part/float/double`,… | actor-tests/src/test/scala/org/apache/pekko/util/ByteStringBuilderSpec.scala:22-38 ;… | Q-UTIL-12 |
| AC-UTIL-006.4 | ByteIterator (lectura de primitivos con byte order, getBytes, take/drop) | `ByteIterator` (cursor sobre `Bytes`; `next_byte`, `head`, `len`, `size`,… | actor-tests/src/test/scala/org/apache/pekko/util/ByteIteratorSpec.scala:24-93 ;… | Q-UTIL-12, Q-UTIL-23, Q-UTIL-24 |
| AC-UTIL-006.5 | ByteStringInputStream / ByteStringOutputStream (adaptadores java.io) | `ByteString::as_input_stream` (= `UnsynchronizedByteArrayInputStream` sobre los mismos… | actor-tests/src/test/scala/org/apache/pekko/util/ByteStringInputStreamSpec.scala:26-53 | Q-UTIL-12, Q-X-28 |
| AC-UTIL-006.8 | ByteString: serialización Java (SerializationProxy, identidades 0/1/2) | sin equivalente directo (serialización Java); depende de Q-X-3/Q-CFG-11 y del módulo… | actor-tests/src/test/scala/org/apache/pekko/util/ByteStringSpec.scala:2461-2527 | Q-CFG-11, Q-UTIL-11, Q-UTIL-12, Q-UTIL-26, Q-X-3 |
| AC-UTIL-006.6 | ByteString: factorías y conversiones (String, Array, ByteBuffer, Base64,… | `ByteString::from_array[_range\|_unsafe]`, `from_ints`, `from_string[_with_charset\|_in]`,… | actor-tests/src/test/scala/org/apache/pekko/util/ByteStringSpec.scala:420-440 ;… | Q-UTIL-12, Q-UTIL-22 |
| AC-UTIL-008 | SubclassifiedIndex / Subclassification | Rust no tiene herencia: clasificador por `TypeId` + jerarquía declarada (trait de "canal… | actor-tests/src/test/scala/org/apache/pekko/event/EventStreamSpec.scala:172-303 | Q-UTIL-10, Q-X-6 |
| AC-UTIL-013 | StablePriorityQueue / PriorityQueueStabilizer | `BinaryHeap<(prio, seq, T)>` | actor-tests/src/test/scala/org/apache/pekko/dispatch/StablePriorityDispatcherSpec.scala:2… | Q-UTIL-10, Q-X-28 |
| AC-UTIL-016.3 | Collections (EmptyImmutableSeq, PartialImmutableValuesIterable) | `Vec`/iteradores nativos | derivada del código (ver bloque de contrato) | Q-UTIL-11, Q-UTIL-20 |
| AC-UTIL-016.9 | ManifestInfo (versiones de módulos Pekko en el classpath) | constante de versión del crate; chequeo mixto n/a | actor-tests/src/test/scala/org/apache/pekko/util/ManifestInfoSpec.scala:26-46 | Q-CFG-5, Q-UTIL-11, Q-UTIL-6 |
| AC-UTIL-016.10 | JavaVersion (major de java.specification.version) | n/a: no hay JVM (propuesta de exclusión en Q-UTIL-11) | derivada del código (ver bloque de contrato) | Q-UTIL-11, Q-UTIL-33 |
| AC-UTIL-016.11 | FlightRecorderLoader (carga de JFR vía reflexión) | n/a: `tracing` (Q-CFG-7) | derivada del código (ver bloque de contrato) | Q-CFG-7, Q-UTIL-11 |
| AC-UTIL-018.4 | SameThreadExecutionContext (ejecuta el callback inline, 'parasitic') | n/a salvo SameThreadExecutionContext (callback inline) | actor-tests/src/test/scala/org/apache/pekko/dispatch/SameThreadExecutionContextSpec.scala… | Q-UTIL-11, Q-X-4 |
| AC-UTIL-018.5 | ScalaBatchable (marca de ejecución por lotes en 2.12/2.13/3) | n/a: sin equivalente en Rust (propuesta; Q-UTIL-11) | derivada del código (ver bloque de contrato) | Q-UTIL-11, Q-X-4 |
| AC-UTIL-020 | Acceso Unsafe y offsets de campos (Unsafe.java, AbstractActorRef,… | `std::sync::atomic` (`AtomicPtr`, `AtomicU32`) / `arc-swap` | actor-tests/src/test/scala/org/apache/pekko/util/AsciiStringCopySpec.scala:22-45 | Q-UTIL-11, Q-UTIL-19 |
| AC-UTIL-021 | Filtros MiMa (compatibilidad binaria) | N/A (en Rust: semver + `cargo-semver-checks`) | derivada del código (ver bloque de contrato) | Q-UTIL-11 |
| AC-UTIL-022 | UnsynchronizedByteArrayInputStream, ByteStringInputStream, ByteBufferCleaner | `rakka_actor::util::byte_string::UnsynchronizedByteArrayInputStream` (`new`,… | actor-tests/src/test/scala/org/apache/pekko/io/UnsynchronizedByteArrayInputStreamSpec.sca… | Q-UTIL-11, Q-UTIL-12, Q-UTIL-25, Q-UTIL-31 |
| AC-UTIL-025 | Helpers.currentTimeMillisToUTCString y Helpers.timestamp (formato de hora para… | `fn current_time_millis_to_utc_string(i64) -> String` y `fn timestamp(i64) -> String` | actor-tests/src/test/scala/org/apache/pekko/event/LoggerSpec.scala:283-317 | Q-UTIL-10, Q-UTIL-18 |
| AC-UTIL-027 | Clock / NanoClock / ScheduledClock (reloj interno basado en nanoTime) | `util::clock`: trait `Clock` (`current_time`, `earlier_time(i64 ns)`), `NanoClock`… | - (sin spec en upstream: PlatformOracle CK-*; tests/platform_spec.rs) | Q-UTIL-11 |

## Gates y criterio de cierre

```bash
cargo fmt --all --check
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo llvm-cov --workspace --lcov --output-path target/lcov.info   # cobertura de líneas nuevas o modificadas >= 90 %; reportar comando, resultado y líneas no cubiertas con motivo
```

La spec se cierra únicamente cuando: (1) todos los gates pasan; (2) cada aserción `A#` de cada fila tiene un test que se observó fallar y luego pasar; (3) la cobertura de líneas nuevas o modificadas es >= 90 % y está documentada; (4) las columnas `impl` y `validation` del inventario reflejan lo demostrado (`partial` si queda una decisión abierta o una diferencia); (5) las diferencias observables respecto de Pekko están anotadas con su `Q-`. Tests verdes no equivalen a paridad.

## Siguiente

Spec 03 `AC-CFG-1` (`03-ac-cfg-1.md`).
