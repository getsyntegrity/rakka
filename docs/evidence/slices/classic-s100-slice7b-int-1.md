# Numbers read by the size getters (AC-CFG-017.3, divergence in a `done` row)

Typesafe Config 1.4.9 reads `getBytes`/`getMemorySize` of a number, or of a string that holds one, as `getLong` does:
truncated and saturated at the limits of a `long`, then refused if negative. Rakka parsed the text as `<number> <unit>`
and refused `x = 9223372036854775808` as out of range.

Expected values: `co-0294..co-0334`, recorded with `rust-anything app record` from `ConfigOriginOracle.java` (JDK 17).
The numbering leaves `co-0067..co-0293` to the unintegrated configuration branches. This branch depends on none of them.

| Clause | Code | Recorded cases |
|---|---|---|
| number beyond a `long` saturates | `Config::get_bytes` | co-0294..co-0299 |
| negative number fails, with the saturated value in the text | `units::non_negative_size` | co-0296, co-0300..co-0302, co-0316..co-0319 |
| fraction truncated; the strings `Long.parseLong`/`Double.valueOf` accept | `units::number_from_text` | co-0303..co-0309, co-0320, co-0321 |
| other values: `BadValue` or `WrongType` | `Config::get_bytes` | co-0310..co-0315, co-0322 |
| a number with a unit still fails outside a `long` | `units::parse_size` | co-0314, co-0315 |
| `getLong`, `getInt`, `getIntList`, `getDouble` read the same numbers | `Config::number_of`, `get_int_list` | co-0323..co-0327 |
| `getDuration` (already matched: characterization) | unchanged | co-0328..co-0334 |

RED, before the change (`cargo test -p rakka-actor --test recorded_pekko recorded_config_origin`):

```text
case co-0295 (bytes | x = 9223372036854775808): expected "... -> ok 9223372036854775807\n",
got "... -> ERR BadValue [... size-in-bytes value is out of range for a 64-bit long: '9223372036854775808']\n"
```

GREEN: `cargo test -p rakka-actor`, all passed. The harness writes the exponent of `getDouble` with Java's capital `E`.

Limit: a hexadecimal floating string with a significand of more than 32 digits, leading zeros aside, is not read as a
number; no recorded case covers hexadecimal beyond `0x1p4`. The suffix and hexadecimal branches follow the Javadoc of
`Double.valueOf(String)`.

No public API change. Two mutants registered, not run (Q-X-23); two re-anchored.
