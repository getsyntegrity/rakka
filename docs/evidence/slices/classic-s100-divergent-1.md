# Unicode white space in the configuration parser (AC-CFG-017.2, .4, .5, AC-UTIL-002.4; all four `partial` since 2026-11-30 for the error origin, see their notes)

Found by the audit of the `done` rows (2026-11-30). Typesafe Config 1.4.9 trims, around unquoted tokens, keys, substitution
paths and getter paths, exactly: U+0009, U+000B..000D, U+001C..001F, U+0020, U+00A0, U+1680, U+2000..200A, U+2028, U+2029,
U+202F, U+205F, U+3000 and U+FEFF; U+0085 is ordinary text. Measured through the library (JDK 17) with a throwaway black-box
probe over the whole Basic Multilingual Plane (not committed). Rakka's lexer used `char::is_whitespace` (U+0085 in, U+001C..001F
out) and `str::trim` for paths; the size and duration getters already used the right set.

| Clause | Code | Recorded cases |
|---|---|---|
| booleans (AC-CFG-017.4) | `parse::is_config_space` in the lexer | co-0397..co-0402 |
| literal strings (AC-CFG-017.5) | the same | co-0403..co-0406 |
| durations and `ConfigOps` durations (AC-CFG-017.2, AC-UTIL-002.4) | the same, `units::split_unit` | co-0407..co-0411 |
| substitution paths, keys, concatenations (AC-CFG-017.7) | `parse_path` | co-0412..co-0418 |

Expected values: co-0397..co-0418, recorded with `rust-anything app record` from `ConfigOriginOracle.java`.

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_config_origin`), before the change:
`case co-0397 (bool | x = on\u001C): expected "... -> ok true", got "... -> ERR WrongType [...]"`. GREEN: 1 passed.

Not covered here: the origin of a multi-line or merged value in errors (`String: 3`, `String: 1-4`) and a newline before `=`,
both noted in AC-CFG-017.7
(`partial`). The multi-line origin is not exclusively that row's: it also keeps AC-CFG-017.2 and .4 `partial` (2026-11-30).
