# `ByteStringBuilder.putLongPart` with a negative `n` (AC-UTIL-006.3)

Found by the audit of the `done` rows (2026-11-30): Rakka wrote nothing and succeeded. Pekko 2.0.0 does not validate `n`; it
adds it to the builder's lengths (`util/ByteString.scala`, `putLongPart`, `fillArray`, `result`; measured with the jar).

| Behaviour | Code (`src/util/byte_string/builder.rs`) | Test / recorded case |
|---|---|---|
| takes back `-n` bytes not yet handed to a `result` or covered by an `append` | `take_back` | uc-0575, uc-0577; `put_long_part_writes_the_low_bytes_and_wraps_its_shifts` |
| beyond them, `result` fails: no segment, two segments; with one it returns that segment; with three or more the first `length` bytes | `result` | uc-0575, uc-0576, uc-0577 |
| a later write fails with `ArrayIndexOutOfBoundsException` | `temporary` | `taking_back_more_than_was_written_corrupts_the_builder_until_it_is_cleared` |
| `clear` repairs it | `clear` | uc-0576; the same unit test |

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_util_core`), before the change:
`case uc-0575: expected "... ok 2 <0102> len=2 ...", got "... ok 3 <010203> len=3 ..."`. GREEN: 1 passed. The unit test of the
corrupted builder was written after the change (characterization of the new behaviour). The older assertion that a negative
`n` writes nothing was wrong and was replaced.

**State: `partial`.** Not reproduced: a negative `length` (`len()` is `usize`, answers 0); the array capacity in the text of
the `ArrayIndexOutOfBoundsException`; an appended `ByteString` of several fragments counting as several segments (Rakka has
no fragments, Q-UTIL-12). The text of the range error of `putBytes` stays as recorded before.

API: the signatures are unchanged. `put_*`, `result` and `io::Write` can now panic with a `Throwable` on a builder corrupted
by a negative count, which could not happen before. No consumer in the repository passes a negative count.
