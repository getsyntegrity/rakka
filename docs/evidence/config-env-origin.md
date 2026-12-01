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

Dónde se observó y renumeración: el RED de la parte 1 se observó en la primera pila local (`slice/classic-config-env-origin-1` a `-3`, partes 1/3 a 3/3), sobre el código de producción de c177b871. La pila se reconstruyó sobre d789145b (`-final-1` a `-final-8`) y se renumeró: los asuntos de commit dicen `1/5` a `3/5` en las tres primeras y `/8` desde el commit de decisiones. El RED no se volvió a observar sobre d789145b; entre c177b871 y d789145b `crates/rakka-actor/src/config` no cambió.

Mutantes registrados y no ejecutados (Q-X-23): ver `mutation-pending.tsv`.

## Parte 2: origen de las concatenaciones

RED (2026-11-28), casos `co-0033..co-0054` con el código de la parte 1: 19 de 22 difieren; el primero:

```
case co-0033 (dur | x = ${RAKKA_ENV_TEXT}s): expected "... [merge of env variables,String: 1: Invalid value at 'x': ...]",
got "... [env variables: Invalid value at 'x': ...]"
test result: FAILED. 0 passed; 1 failed
```

Reglas medidas: líneas de texto se unen en `String: a-b`; `env` con `env` sigue siendo `env variables`; orígenes
distintos dan `merge of A,B` sin repetir el prefijo de una parte; la misma descripción dos veces queda sin prefijo
(`env variables,String: 1`); el texto escrito entre dos sustituciones cuenta como una sola pieza.

El origen sólo describe: lo que `renderWithRedactions` oculta no depende de él (Q-CFG-37,
`config-env-redaction.md`), aunque Typesafe Config muestra una concatenación que contiene la variable.
