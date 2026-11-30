# Durations, units, exponents and doubles (AC-CFG-017.2 and .3, independent review)

These differences predate this stage, in rows that were `done`. Confirmed with the oracle (Typesafe Config 1.4.9,
JDK 17) and fixed, except the last one below.

| Difference | Fix | Recorded cases |
|---|---|---|
| `getDuration` refused hexadecimal doubles and a number with control characters | read like `Double.valueOf` | co-0359..co-0368 |
| what is trimmed and what a unit letter is (every script) | `is_trimmed`, `is_letter` | co-0369..co-0378 |

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_config_origin`):
`case co-0359 (dur | x = "-0x0p0"): expected "... -> ok 0", got "... -> ERR BadValue [...]"`. GREEN:
`cargo test -p rakka-actor`, all passed.

The second half of this fix (exponents, memory sizes, whole numbers: co-0379..co-0396), the API change and Q-CFG-42 are in the next slice of the stack.
