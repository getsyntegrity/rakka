# Origen de entorno en errores de configuración (AC-CFG-017.2-.5, .7; Q-CFG-15 (a))

Casos `co-*` grabados con el oráculo (`ConfigOriginOracle.java`, Typesafe Config 1.4.9, JDK 17). Cada caso fija sus
variables `RAKKA_ENV_*` (`env.add` de la grabación); ninguno depende de variables de la máquina.

## Parte 1: valor de una variable de entorno, `null` y desborde en listas

RED (2026-11-28), `cargo test -p rakka-actor --test recorded_pekko recorded_config_origin` con el código de producción de
`origin/feat/pekko-rust-pilot-migration` (c177b871):

```
case co-0001 (dur | x = ${RAKKA_ENV_TEXT}): expected "... -> ERR BadValue [env variables: Invalid value at 'x': No number in duration value 'abc']\n",
got "... -> ERR BadValue [String: 0: Invalid value at 'x': No number in duration value 'abc']\n"
test result: FAILED. 0 passed; 1 failed
```

La misma ejecución, caso por caso contra el binario, mostró además de `String: 0`:
`getDuration`/`getBytes` sobre `null` decían `expected DURATION`/`MEMORY SIZE` (Typesafe: `expected STRING`), y
`getIntList` con un elemento fuera de `int` decía `list of ... rather than list of 32-bit integer` (Typesafe:
`has type out-of-range value 3000000000 rather than 32-bit integer`, también con texto).

GREEN: mismo comando, `1 passed`.

Mutantes registrados y no ejecutados (Q-X-23): ver `mutation-pending.tsv`.
