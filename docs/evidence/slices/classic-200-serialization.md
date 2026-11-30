# Serialization core (AC-SER)

New module `crates/rakka-actor/src/serialization/`. Pekko paths are under `actor/src/main/scala/org/apache/pekko/serialization/`;
oracle `oracle/src/main/java/pilot/SerializationOracle.java`, 61 cases `se-0001..se-0061` (ids below), replayed by
`recorded_serialization_cases_match_pekko`. Independent review: pending.

## Rows proposed as `done` (Q-X-25)

| Row | Clause | Pekko | Code | Tests and cases |
|---|---|---|---|---|
| 003.2 | Long 8 / Int 4 little-endian bytes, ids 18/19 | `PrimitiveSerializers.scala:27-102` | `primitive.rs` | `longs_are_*`, `ints_are_*`; `LONG-*`, `INT-*` |
| 003.2 | buffer in the buffer's order; overflow and underflow | `:35-40` | `ByteOrder`, `Codec::put/take` | the same; `BUFFER-long*`, `BUFFER-int`; underflow unit only |
| 003.2 | short input fails at the highest index, extra bytes ignored | `:54-63` | `Codec::decode` | `READ-long-*`, `READ-int-*` |
| 003.2 | `java.lang.Long`/`Integer`, `scala.Long`/`Int` bound | `reference.conf:873-876` | `message_types.rs`, `registry.rs` | `the_classes_of_reference_conf_*`, `LONG-*`, `INT-*` |
| 003.3 | UTF-8 both ways, malformed input replaced, id 20 | `:107-127` | `primitive.rs`, `Charset::Utf8` | `STR-*`, `UTF8-*` |
| 003.3 | ByteString bytes, id 21, all four class names; partial copy then overflow | `:132-161` | `primitive.rs`, `message_types.rs` | `BYTESTRING-abc`, `BUFFER-bytestring-overflow`, `the_classes_of_reference_conf_have_their_serializers` |
| 009 | per-thread depth, `> max` fails with the fixed text, released also on failure | `NestedDeserialization.scala:38-65` | `wire.rs` `NestingLevel` | `nesting_beyond_*`; `NEST-*` |
| 009 | default 32 from `serialization-max-nesting-depth` | `reference.conf:827-832` | `registry.rs` | `nesting_beyond_*` |

Not expressible: a non-`Long`/`String` message is a `ClassCastException` without the JVM's message; `null` into these
serializers has no input in Rust and no spec asserts it (what Pekko does with it was not recorded; the reviewer may
decide it belongs to Q-SER-7). A `String` holds no lone surrogate.

## Dependencies of those rows

| Dependency | Pending part | Needed here? |
|---|---|---|
| AC-SER-001.1/001.2 (`partial`) | Java serializer priority, log, creation with the system | No: no clause observes them |
| AC-SER-001.3 (`partial`) | transport information, deprecated manifest-class variant | No: the nesting limit does not depend on them |
| AC-SER-002 (`partial`) | `null` in assertion A1 (Q-SER-7) | No |

## Rows left `partial`

| Row | Implemented | Missing |
|---|---|---|
| 001.1 | `resolution.rs` (`RESOLVE-*`, ambiguity warning to a listener) | Java priority (Q-SER-2); warning in the system log (AC-SER-014) |
| 001.2 | `registry.rs` (`LOAD-*`) | built with the ActorSystem (AC-SER-014, Q-SER-6); disallowed Java binding (Q-SER-2) |
| 001.3 | `wire.rs` (`ID-*`, `MANIFEST-*`) | transport information (Q-SER-3); `deserialize(bytes, id, Option[Class])` |
| 002 | `serializer.rs` | `null` (Q-SER-7) |
| 003.1 | `builtin.rs` (`NULL`, `BYTES-abc`) | `toBinary(null) = null` (Q-SER-7) |
| 003.4 | `boolean.rs` (`BOOL-*`, `READ-bool-*`) | text of an arbitrary object (Q-SER-8) |
| 003.5 | defaults without `java` | Q-SER-2 |
| 005 | `setup.rs`, `registry.rs` | system creation fails (AC-SER-014); Java replacement (Q-SER-2) |

## Findings

- Unrelated candidate bindings: `bindings` is built from a `Map` keyed by `Class` (`Serialization.scala:498-520`), so Pekko's
  order among unrelated classes follows identity hashes, not the configuration. Rust keeps a fixed order.
- The oracle changed two things written from the source: an encoded surrogate is one U+FFFD, and the duplicate-identifier
  message names `NullSerializer$`.

## Public API (all new)

`rakka_actor::serialization`: `Serialization`, `Serializer`, `SerializerWithStringManifest`, `StringManifest`,
`ByteBufferSerializer`, `ByteOrder`, `MessageTypes`, `SerializationError`, `SerializationSetup`, `SerializerDetails`,
`SerializerContext`, `SerializerFactory`, `serializer_factories`, `manifest_for`, `identifier_from_config`, and the built-in
serializers. No existing API changed. `Settings` still rejects `serialize-messages`/`serialize-creators`.

## TDD

Observed RED before each production change (`todo!` failures for the class names, SPI, byte-array serializers, factories,
registry, resolution and wire; compile failure for the primitive serializers). The surrogate assertion and
`the_classes_of_reference_conf_have_their_serializers` are characterizations added after the code.
