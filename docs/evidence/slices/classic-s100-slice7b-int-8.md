# Durations, units, exponents and doubles (AC-CFG-017.2 and .3, independent review)

These differences predate this stage, in rows that were `done`. Confirmed with the oracle (Typesafe Config 1.4.9,
JDK 17) and fixed, except the last one below.

| Difference | Fix | Recorded cases |
|---|---|---|
| `getDuration` refused hexadecimal doubles and a number with control characters | read like `Double.valueOf` | co-0359..co-0368 |
| what is trimmed and what a unit letter is (every script) | `is_trimmed`, `is_letter` | co-0369..co-0378 |
| exponents `BigDecimal` refuses (outside an `int`, or a scale outside it) were read as 0; long ones were refused | `exact_decimal` | co-0379..co-0385 |
| `getMemorySize` beyond a `long` is an `IllegalArgumentException` | `get_memory_size` | co-0386..co-0390 |
| a whole number written with a fraction or exponent is a `long` (`getDouble` of `-0.0` is `0.0`) | `number_value` | co-0391..co-0396 |

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_config_origin`):
`case co-0359 (dur | x = "-0x0p0"): expected "... -> ok 0", got "... -> ERR BadValue [...]"`. GREEN:
`cargo test -p rakka-actor`, all passed.

**API change (incompatible for an exhaustive match):** `ConfigErrorKind` has a new variant `IllegalArgument`. No
consumer in the workspace matches it exhaustively outside `ConfigErrorKind::java_name`.

The letter ranges above ASCII (378) were measured through the oracle, one request per character.

Differentials (throwaway, not committed):

- every BMP character without surrogates in 12 places of a size, a duration and a number (761 856 requests): 0 differ;
- random numeric strings and tokens, decimal and hexadecimal, through nine getters, seeds 1 to 4, 600 000 requests:
  0 differ. Doubles were compared by value: JDK 17's `Double.toString` does not always print the shortest digits.

## Not matched: Q-CFG-42 (proposed), so AC-CFG-017.3 is `partial`

Sizes whose exponent is in the hundreds of millions. Measured, not recorded: `1e-2147483647 B`, `1e-646456000 B`,
`1e646456000 B`, `1e2147483647 B` give `ArithmeticException: BigInteger would overflow supported range`;
`1e-30000000 B` gives 0 after 7 s; `1e-300000000 B` had not finished after 3 minutes. Rakka answers 0 for a negative
exponent and refuses an exponent that would add more than 10 000 000 zeros.

## Found and left in a `partial` row

An unescaped control character inside a quoted string (tab included) is a parse error in Typesafe Config and is
accepted by Rakka: noted in AC-CFG-017.7.

Four mutants registered and four re-anchored, none run (Q-X-23).
