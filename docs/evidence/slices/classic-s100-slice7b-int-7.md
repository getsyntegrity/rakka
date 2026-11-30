# Numbers from strings, second pass (AC-CFG-017.3, independent review of int-1)

Differences found by the review, confirmed with the oracle and fixed in `config/units.rs`:

- `Long.parseLong` and `BigDecimal` read the decimal digits of any script (`getLong`, `getInt`, `getDouble`,
  `getBytes`, `getMemorySize`, also before a unit and in the exponent). `Double.valueOf` and `getDuration` do not.
- A hexadecimal exponent beyond an `i64` saturates by its sign.
- A significand of any length is read: its leading digits plus a sticky bit.
- A hexadecimal value is rounded once, subnormals included (`0xc5c484ddcee511p-1079`, bits `62e2426ee7729`).
- The doc comment of `out_of_int_range` is back on it.

Expected values: `co-0335..co-0358`. A HOCON escape inside a case id is written `\u`; the harness now undoes every
`\uXXXX` of an id, as the oracle's `unesc` does, and writes doubles as `Double.toString` does for these values.

RED (`cargo test -p rakka-actor --test recorded_pekko recorded_config_origin`):

```text
case co-0335 (long | x = "١٢"): expected "... -> ok 12", got "... -> ERR WrongType [...]"
```

GREEN: `cargo test -p rakka-actor`, all passed. Two mutants registered, not run (Q-X-23).
