# Redacción de valores de variables de entorno (AC-UTIL-002.5, Q-CFG-37)

## Instrucción del Owner

2026-11-28, transmitida por el agente coordinador; Q-CFG-37 sigue `proposed` hasta que el Owner la registre:
«keep Rakka's secret protection; do not reproduce Typesafe Config's exposure of sensitive values; this semantic
difference is authorized exclusively for security reasons; document its exact scope and add regression tests, including
partial interpolations such as prefix-${SECRET}; the oracle must distinguish this approved difference from an unexpected
divergence, without hiding or silently removing the scenario».

## Alcance exacto

- Oculto como `"<env variable>"` en `Config::render_with_redactions` (y por tanto en `Settings`): todo valor de texto que
  salió de una variable de entorno o contiene uno. Sola, delante, detrás, en medio, repetida, a través de otra clave o de
  una autorreferencia, dentro de objetos y listas, con `${?X}`, en una sub-configuración y tras `with_fallback`.
- Se muestra: un texto sin ninguna variable, también cuando el `${?X}` ausente no aporta nada.
- Se oculta el valor entero: el texto escrito junto a la variable tampoco se ve.
- No cambia: los comentarios de origen, los mensajes de error (que, como los de Typesafe Config, pueden citar el
  valor), los getters, `render_concise` y la sustitución de `user.name` por `<username>`.
- Mecanismo: `Val::holds_env`, que pone la búsqueda en el entorno y propaga la concatenación. No depende de cómo se
  describa el origen.

## TDD

RED (2026-11-28), `cargo test -p rakka-actor --lib environment_variable` sobre el código anterior:
13 de las 16 formas imprimían el valor (todas las que no empiezan por la variable) y también la sub-configuración:

```
left: ["x = prefix-${SECRET}", "x = prefix-${SECRET}-suffix", "x = prefix ${SECRET} ${SECRET}", ...]
test result: FAILED. 1 passed; 2 failed
```

GREEN: mismo código de test, `config::tests` completo en verde.
`CARGO_PKG_NAME`, que `cargo test` siempre define, hace de secreto: ningún test modifica el entorno.

Mutantes registrados y no ejecutados (Q-X-23): ver `mutation-pending.tsv`.

## Cómo distingue el replay la diferencia aprobada

`cases/approved-differences.tsv`, una fila por caso: id, decisión, documento y la salida exacta de Rakka. El caso se
ejecuta y la grabación de Typesafe Config no se toca. `replay.py`, `replay_subset.py` y `tests/recorded_pekko.rs`:

- sólo aceptan esa salida, con el código de salida grabado; cualquier otra es una divergencia;
- fallan si la fila sobra: el caso coincide con Pekko, no existe, o la salida aprobada es la grabada;
- la cuentan aparte (`+ N approved difference`): ni acierto ni divergencia.

Ninguna herramienta exige que la decisión esté en `owner-decisions.tsv`: sólo que su id exista en `register.tsv`.
RED (2026-11-28), `test_approved_differences.py` antes de la implementación: `FAILED (failures=3, errors=4)`.

## Casos marcados

`co-0051` (`${X}s`), `co-0053` (`y = ${X}s`, `x = ${y}${y}`) y `co-0054` (`[q${X}, ${X}]`). La salida aprobada es la
grabada con sólo los valores que contienen la variable cambiados por `"<env variable>"`; comentarios de origen iguales.
Con la grabación sin marca, `recorded_config_origin_cases_match_pekko` falla en `co-0051`; marcada, pasa.
