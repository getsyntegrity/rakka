# `ByteStringBuilder.putLongPart` with a negative `n` (AC-UTIL-006.3)

Found by the audit of the `done` rows (2026-11-30): Rakka wrote nothing and succeeded. Pekko 2.0.0 does not validate `n`; it
adds it to the builder's lengths (`util/ByteString.scala`, `putLongPart`, `fillArray`, `result`; measured with the jar).

| Behaviour | Code (`src/util/byte_string/builder.rs`) | Test / recorded case |
|---|---|---|
| takes back `-n` bytes written since the last segment (`result`, `append`, `add_all`) | `take_back` | uc-0575, uc-0577; `put_long_part_writes_the_low_bytes_and_wraps_its_shifts` |
| beyond them, `result` fails with no segment or two; with one it returns that segment; with three or more its length is `length` | `result` | uc-0575, uc-0576, uc-0577 |
| a later write fails with `ArrayIndexOutOfBoundsException` | `temporary` | `taking_back_more_than_was_written_corrupts_the_builder_until_it_is_cleared` |
| `clear` repairs it | `clear` | uc-0576; the same unit test |

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_util_core`), before the change:
`case uc-0575: expected "... ok 2 <0102> len=2 ...", got "... ok 3 <010203> len=3 ..."`. GREEN: 1 passed. The unit test of the
corrupted builder was written after the change (characterization of the new behaviour). The older assertion that a negative
`n` writes nothing was wrong and was replaced.

**State: `partial`.** Not reproduced:

- a negative `length` (`len()` is `usize`, answers 0);
- the array capacity in the text of the `ArrayIndexOutOfBoundsException`, which for `put_bytes` on a corrupted builder is
  also another text (`arraycopy: destination index -N out of bounds for byte[C]`);
- after a take-back, `put_shorts`/`put_ints`/`put_longs`/`put_floats`/`put_doubles` of an array: Pekko throws
  `IndexOutOfBoundsException`, also for an empty array; Rakka throws `ArrayIndexOutOfBoundsException`, and succeeds for an
  empty one;
- three or more segments and a take-back (three appends, then 2 back): Pekko's result says length 4 while its `toString`
  and iterator show all 6 bytes; Rakka returns the first 4 bytes;
- an appended `ByteString` of several fragments counting as several segments (Rakka has no fragments, Q-UTIL-12);
- `add_all` is always the `addAll` of an array-backed sequence; Pekko writes a `List`, and a `Vector` only if its length fits
  the capacity already allocated (with none allocated it makes a segment of its own), to the temporary array, from which a
  negative `n` can take bytes back.

The text of the range error of `putBytes` on a sound builder stays as recorded before.

## Review finding (applied)

The first version wrote what `add_all` received into the temporary array: `add_all([1,2])`, `put_long_part(-1)`, `result`
gave `[1]` where Pekko gives `[1,2]`, and a take-back followed by `add_all` threw where Pekko succeeds. Case uc-0580
(RED: `expected "... 1 <0102> len=2 ...", got "... 1 <01> len=1 ..."`; GREEN: 1 passed).

API: the signatures are unchanged. `put_*`, `result` and `io::Write` can now panic with a `Throwable` on a builder corrupted
by a negative count, which could not happen before. No consumer in the repository passes a negative count.
