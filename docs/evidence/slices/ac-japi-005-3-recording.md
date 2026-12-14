# AC-JAPI-005.3: recorded behaviour (rust-anything 5.2.0, Pekko 2.0.0, JDK 17, 2026-12-14)

`rust-anything record` ran a Java adapter that builds a throwable from a class name and calls
`org.apache.pekko.japi.Throwables`. Full recording and adapter:
`rakka-evidence-archive/japi-005-3-java-first-pilot/`, `cases.jsonl` SHA256
`abf1c4ab8b4560adaf4e2cf9b7a5b9670358a112fd6060ff4604d9dfe4131497`.

| Set | Cases | What it is | Verified by (pending the external run) |
|---|---|---|---|
| Recorded | 500 | 250 per function | `rust-anything diff` against the production methods |
| Committed | 78 | the 39 hand-picked class names per function, byte-identical lines of the 500 | `tests/japi_throwables.rs` |
| Not committed | 422 | 211 generated random strings per function; none names a JVM class; all non-fatal | `rust-anything diff` only |

**Semantic coverage is the 38 named JVM/Scala types, not 500 cases.** `isNonFatal` is the negation of `isFatal`, so
the two functions give one verdict per type; the `ControlThrowable` row is answered by a `BreakControl`, so 37
distinct runtime classes were observed. Of the 500 cases, 76 name such a type and 424 name no class at all (422
generated strings and `com.example.UserError` twice).

The 422 exercise one branch (a name that is no class, which the adapter turns into a user `Exception`), so committing
them would add no behaviour and would exceed the 400-line slice. Nothing was deleted or re-recorded.

The adapter, not Pekko, chooses the instance for an unknown name, and for the abstract classes `VirtualMachineError`
(anonymous subclass) and `ControlThrowable` (`BreakControl`). The adapter's comment calls the latter a trait: in Scala
2.13.18 it is `public abstract class ControlThrowable extends Throwable`.

This recording was made inside an agent session, which the Owner policy of 2026-12-08 does not allow. The external run
records again and compares the 78 committed lines byte for byte.

## Semantic partitions

`NonFatal` is five `instanceof` tests (`javap -c` of `scala.util.control.NonFatal$`, 2.13.18): `VirtualMachineError`,
`ThreadDeath`, `InterruptedException`, `LinkageError`, `ControlThrowable`. It never reads the cause.

| Partition | Pekko | Evidence |
|---|---|---|
| Documented JDK and Scala fatal types, by name (27 of the 39 names) | fatal | 500-case recording |
| Other JDK types by name (11) and one unknown name | non-fatal | 500-case recording |
| Random unknown names (211, one branch) | non-fatal | recording and `diff` only |
| User subclass of each of the 5 roots, and of `OutOfMemoryError` | fatal | shapes |
| `NoStackTrace` without `ControlThrowable` | non-fatal | shapes |
| Fatal cause inside a non-fatal exception | non-fatal | shapes |
| `ActorKilledException`, a class the runtime knows: same supertypes and verdict without declaring any | non-fatal | shapes |
| Non-fatal `Error`s: user's, `AssertionError`, `IOError`, `ServiceConfigurationError`, `AnnotationFormatError`, `scala.NotImplementedError` | non-fatal | shapes |
| `ControlThrowable` mixed into a `RuntimeException` | cannot exist: it is a class, not a trait | `javac` refuses it |

Shapes: `tests/oracle/japi-throwables-shapes.tsv`, 15 JVM instances. They passed on first run: `is_fatal` already
answered them, so they have no RED of their own; the external negative control shows the tests can fail.

A declaration that no JVM class can have, such as `ControlThrowable` after `java.lang.RuntimeException`, is ignored like
any other declaration over a class the runtime knows.

Known limit: a sweep of `java.*`, `scala.*` and `org.apache.pekko.*` found 37 fatal classes. The 10 that `FATAL` does not
name are compiler output, not API (`NonLocalReturnControl$mc?$sp`, 9; `JavaCollectionWrappers$$anon$7`, 1): given by name
alone, without superclasses, they read as non-fatal. **Unresolved:** Q-SUP-1(d) ratifies, for deciders, `Exception` by
default, declared hierarchies and no general emulation of Java's exceptions; whether that covers `isFatal` is not
decided. AC-JAPI-005.3 stays partial.

`sneakyThrow` (`Throwables.scala:60`) is `actor::fault::throw`: it unwinds with the given `Throwable`, and its `-> !`
fits any result type. Payload tests: `event/logging/tests.rs`, `tests/classic_watch_with_typed.rs`.
`ThrowablesTest.testSneakyThrow` has no 1:1 port.

## Follow-up (not in this slice): the scheduler's fatal list

Pekko's `close()` runs each task inside `case NonFatal(e) => log.error(...)`
(`actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:190-197`), so any fatal error leaves
`close()`; `InterruptedException` is rethrown (`:193`). `actor/scheduler.rs` tests its own 4-root `FATAL` with `is_a`, so
an undeclared `StackOverflowError`, `OutOfMemoryError` or other documented subclass is logged and the next tasks run.
The same classes read as fatal with `is_fatal`. Related: Q-SUP-19 (proposed). No behaviour was changed.
