# Serialization core (AC-SER)

New module `crates/rakka-actor/src/serialization/`. Pekko paths are under `actor/src/main/scala/org/apache/pekko/serialization/`;
oracle `oracle/src/main/java/pilot/SerializationOracle.java`, 61 recorded cases `se-0001..se-0061` (ids below; four `NULL-*` integer ids
are listed but not producible in Rust), replayed by
`recorded_serialization_cases_match_pekko`. Independent review: pending.

## Rows proposed as `done` (Q-X-25)

| Row | Clause | Pekko | Code | Tests and cases |
|---|---|---|---|---|
| 003.3 | UTF-8 both ways, malformed input replaced, id 20 | `:107-127` | `primitive.rs`, `Charset::Utf8` | `STR-*`, `UTF8-*` |
| 003.3 | ByteString bytes, id 21, all four class names; partial copy then overflow | `:132-161` | `primitive.rs`, `message_types.rs` | `BYTESTRING-abc`, `BUFFER-bytestring-overflow`, `the_classes_of_reference_conf_have_their_serializers` |
| 009 | per-thread depth, `> max` fails with the fixed text, released also on failure | `NestedDeserialization.scala:38-65` | `wire.rs` `NestingLevel` | `nesting_beyond_*`; `NEST-*` |
| 009 | default 32 from `serialization-max-nesting-depth` | `reference.conf:827-832` | `registry.rs` | `nesting_beyond_*` |

A `String` holds no lone surrogate, so that input of `StringSerializer` is outside the Rust domain (Q-X-17).
A message of the wrong type is a `ClassCastException` without the JVM's `class X cannot be cast to class Y` text:
it was not recorded.

## Dependencies of those rows

| Dependency | Pending part | Needed here? |
|---|---|---|
| AC-SER-001.1/001.2 (`partial`) | Java serializer priority, log, creation with the system | No: no clause observes them |
| AC-SER-001.3 (`partial`) | transport information | No: the nesting limit does not depend on them |
| AC-SER-002 (`partial`) | `null` in assertion A1 (Q-SER-7) | No |

## Rows left `partial`

| Row | Implemented | Missing |
|---|---|---|
| 001.1 | `resolution.rs` (`RESOLVE-*`, ambiguity warning to a listener) | Java priority (Q-SER-2); warning in the system log (AC-SER-014) |
| 001.2 | `registry.rs` (`LOAD-*`) | built with the ActorSystem (AC-SER-014, Q-SER-6); disallowed Java binding (Q-SER-2) |
| 001.3 | `wire.rs` (`ID-*`, `MANIFEST-*`) | transport information (Q-SER-3) |
| 002 | `serializer.rs` | `null` (Q-SER-7) |
| 003.2 | `primitive.rs` (`LONG-*`, `INT-*`, `READ-long-*`, `READ-int-*`, `BUFFER-long*`, `BUFFER-int`) | `null` gives 8/4 zero bytes in Pekko, also into a buffer (`NULL-long*`, `NULL-int*`; Q-SER-7) |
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
serializers. `ByteOrder` is `util::swar::ByteOrder`, re-exported. `SerializerContext` is `#[non_exhaustive]` and is also
what the `SerializationSetup` closure receives. `serialize`, `find_serializer_for` and `manifest_for` take a borrowed
`AnyMessage` (what `deserialize` returns) as the message it holds; a `Serializer` called directly needs `as_ref()`.
No existing API changed. `Settings` still rejects `serialize-messages`/`serialize-creators`.

## TDD

Observed RED before each production change (`todo!` failures for the class names, SPI, byte-array serializers, factories,
registry, resolution and wire; compile failure for the primitive serializers). The surrogate assertion and
`the_classes_of_reference_conf_have_their_serializers` are characterizations added after the code.
Review fixes: RED observed for the setup context (compile) and for serializing an `AnyMessage` (`NotSerializableException`).
