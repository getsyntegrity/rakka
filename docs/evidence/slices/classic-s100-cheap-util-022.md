# AC-UTIL-022: `UnsynchronizedByteArrayInputStream` and `ByteBufferCleaner`

Pekko 2.0.0 (`9fbd2283…`). **State: stays `partial`.** One item is open: Q-UTIL-31 (proposed). Everything else below is covered.

## `UnsynchronizedByteArrayInputStream`

Rust: `util/byte_string/streams.rs`. Spec: `actor-tests/src/test/scala/org/apache/pekko/io/UnsynchronizedByteArrayInputStreamSpec.scala`;
the `unsynchronized_stream_*` tests of `util/byte_string/tests.rs` cover it, but several are **not 1:1 ports** (independent
review, 2026-11-29): the `(buf,1,3)`, `(buf,0,4)` and out of bounds `(buf,2,3)` assertions of spec :96-107 and the data of spec
:134-155 differ. Before this row closes, port them or map each assertion to a recorded case.

| Clause | Pekko (java :line; spec :line) | Verification |
|---|---|---|
| `read`, end of stream `-1`, unsigned byte | :121-123; spec :41-50 | spec port; `ST-02` |
| `read(dest)`, `read(dest, off, len)`: range check, `0` for `len == 0`, `-1` at the end | :126-148; spec :82-95 | spec port (`read_range`); `ST-02` |
| `readAllBytes`, `readNBytes(len)` (`len < 0` fails), `readNBytes(dest, off, len)` | :151-174; spec :96-123 | spec port; `ST-06` |
| `mark`/`reset`/`markSupported`, the limit ignored | :111-118,177-179; spec :41-50 | spec port; `ST-02`, `ST-05` |
| `skip` (`n < 0` fails, `min(n, rest)`), `skipNBytes` (`EOFException`) | :182-200; spec :51-81 | spec port; `ST-03`, `ST-06` |
| `transferTo` | :203-211; spec :124-133 | spec port; `ST-06` |
| `available` | :105-107 | spec ports |
| Constructor with offset and length: negative values refused, both clamped, no overflow | :93-102; spec :134-164 | `unsynchronized_stream_range_constructor`; `ST-04` |
| Behaves like `ByteArrayInputStream` over random operation sequences (two documented deviations) | spec :172-260 | recorded seeded scripts `ST-07..ST-10` (`uc-0569..uc-0572`), 100 operations each over every operation, with several streams, both constructors and out of range arguments; `ST-R6`, `ST-R9` |
| "This class does not copy the provided byte array" | :31-32 | `from_bytes` reads the allocation it is handed: `a_stream_over_handed_over_bytes_reads_the_same_allocation` (`new(&[u8])` and `with_range` copy, since a borrowed slice cannot be kept; there is no range constructor taking ownership, and `from_bytes(bytes.slice(..))` is the no-copy equivalent, with the caller doing the clamping) |
| The caller changes the array after construction and the stream sees it | spec :165-171 | **open, Q-UTIL-31** |
| `data`, `dest`, `out` not `null` (`NullPointerException`) | :79,96,127,133,204 | not representable with `&[u8]`, `Bytes`, `&mut [u8]`, `&mut impl Write`; **no decision covers it, Q-UTIL-31** |

`ByteString.asInputStream` and the rope adapters are AC-UTIL-006.5 (`done`). The MiMa filter
`bytestring-inputstream.excludes` is about that method.

## `ByteBufferCleaner` (Q-UTIL-25, accepted with changes)

The decision accepts "not applicable" if Rust's ownership and release model is shown to satisfy the purpose of the class.

Purpose (ByteBufferCleaner.java:24-34): release a direct buffer when its owner decides, instead of at some later garbage
collection, with the caller bound not to touch it afterwards. Members: `clean(buffer)` (failure: `IllegalStateException`),
`isSupported()`. The class is package private; its one user is `DirectByteBufferPool.release` (DirectByteBufferPool.scala:101-102).

| Part of the purpose | Rust | Verification |
|---|---|---|
| Release happens at a point the program controls, without a collector | the last `drop` frees the allocation | `the_memory_is_released_when_its_last_reader_is_dropped_and_not_before` (an owner whose `Drop` is observed) |
| The released buffer is not used afterwards (a warning in Pekko, "bad things will happen") | does not compile | `compile_fail,E0382` example on `ByteString::from_array_unsafe`, next to the same code without the use, which runs |
| `clean` does not fail on a supported runtime; `isSupported` (A3, ByteBufferCleanerSpec.scala:28-35) | `drop` cannot fail and always exists: there is no runtime without it | the test above |

Difference stated: `clean` frees at once even while other views exist (using them is then undefined); Rust frees when the last
view is dropped. A view cannot be left dangling, so the hazard has no equivalent. The buffer pool that calls `clean` is AC-IO;
whether a pooled buffer is kept or dropped is a clause of that row.

## TDD

Behaviour already existed: the two unit tests, the examples and the recorded scripts are characterization and passed on first
run. One of the paired examples first failed because it named a method that does not exist (`length`), which the compiling half of
the pair exposed; it was corrected to `len`. No RED is claimed.

## Checks

`cargo test -p rakka-actor --lib byte_string::streams` (2 passed); `cargo test -p rakka-actor --doc` (4 + 10 passed);
the Rust harness prints the oracle bytes for `uc-0569..uc-0572`.

## Pending

Mutant `input-stream-copies-the-bytes-handed-over` registered, not executed (Q-X-23).
