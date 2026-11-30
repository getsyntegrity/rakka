# AC-IO-012 UnsynchronizedByteArrayInputStream: stays partial

No code changes: the type was implemented with AC-UTIL-022 and AC-UTIL-006.5 (**characterization**, no RED claimed).
`J` = `upstream/pekko/actor/src/main/java/org/apache/pekko/io/UnsynchronizedByteArrayInputStream.java`,
`S` = `upstream/pekko/actor-tests/src/test/scala/org/apache/pekko/io/UnsynchronizedByteArrayInputStreamSpec.scala`,
`R` = `crates/rakka-actor/src/util/byte_string/streams.rs`, `T` = `crates/rakka-actor/src/util/byte_string/tests.rs`.

Run: `cargo test -p rakka-actor --lib -- unsynchronized_stream a_stream_over_handed`, 5 passed; the recorded cases run
in `recorded_util_core_cases_match_pekko`.

| Clause | Source | Code | Test / recorded case | State |
|---|---|---|---|---|
| A1 mark and reset, the limit ignored | S:41-50 | `mark`, `reset`, `mark_supported` | `T` `unsynchronized_stream_supports_mark_reset_and_skip`; uc-0530 | verified |
| A2 `skip(1)` | S:51-56 | `skip` | same test; uc-0531 | verified |
| A3 `skip(50)` over 3 bytes | S:57-65 | `skip` | same test; uc-0531 | verified |
| A4 exception texts and offset after a skip | J:94-99, 133-135, 192-202 | `with_range`, `read_range`, `skip` | `T` `..._range_constructor`, `..._reads_into_arrays`; uc-0530..uc-0532, uc-0536 | verified |
| the other reads, `skipNBytes`, `transferTo`, clamping | J:120-211 | `R` | `T`; uc-0536, uc-0569..uc-0572 | verified |
| `NullPointerException("data"/"dest")` | J:79, 127, 133 | none: a Rust reference is not null | none | **open, Q-UTIL-31 (proposed)** |
| the array is not copied | S:165-171 | `from_bytes` shares; `new(&[u8])` and `with_range` copy | `a_stream_over_handed_over_bytes_...` (`from_bytes` only) | **open, Q-UTIL-31 (proposed)** |

Q-UTIL-31 listed only AC-UTIL-022 as affected (AC-IO-012 is added in int-8): it asks about this class (null arguments, a change of the array after
construction) and this row's conditions name the null checks. The row therefore waits for it.

Not ported: the randomized differential of S:172 on (the seeded scripts uc-0569..uc-0572 cover the same operations).

The contract text described 1.7.1 (`skip` moving past the end, `ArithmeticException`); 2.0.0 skips `min(n, available)`
and `R` does the same. The text is corrected.
