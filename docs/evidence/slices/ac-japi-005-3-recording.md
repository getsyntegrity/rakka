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

The adapter, not Pekko, chooses the instance for an unknown name, for the abstract `VirtualMachineError` (anonymous
subclass) and for the trait `ControlThrowable` (`BreakControl`).

This recording was made inside an agent session, which the Owner policy of 2026-12-08 does not allow. The external run
records again and compares the 78 committed lines byte for byte.
