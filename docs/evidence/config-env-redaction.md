# Redacción de valores de variables de entorno (AC-UTIL-002.5, Q-CFG-37)

## Instrucción del Owner

2026-11-28, transmitida por el agente coordinador; Q-CFG-37 sigue `proposed` hasta que el Owner la registre:
«Mantener la protección de secretos de Rakka. No reproducir la exposición de valores sensibles de Typesafe Config. Autorizo esta diferencia semántica exclusivamente por razones de seguridad. Documentá su alcance exacto y agregá pruebas de regresión, incluyendo interpolaciones parciales como prefix-${SECRET}. El oráculo debe distinguir esta diferencia aprobada de una divergencia inesperada, sin ocultarla ni eliminar silenciosamente el escenario.».

## Alcance exacto

- Oculto como `"<env variable>"` en `Config::render_with_redactions` (y por tanto en `Settings`): todo valor de texto que
  salió de una variable de entorno o contiene uno. Sola, delante, detrás, en medio, repetida, a través de otra clave o de
  una autorreferencia, dentro de objetos y listas, con `${?X}`, en una sub-configuración y tras `with_fallback`.
- Se muestra: un texto sin ninguna variable, también cuando el `${?X}` ausente no aporta nada.
- Se oculta el valor entero: el texto escrito junto a la variable tampoco se ve.
- Oculto en `{:?}` (`Debug`): `Config`, `ConfigValue` y sus valores internos muestran `<env variable>` en lugar de todo
  valor que contiene una variable. `Settings` imprime sólo `name` y `config`: sus demás campos son cadenas leídas de la
  configuración, sin marca. `Deploy` omite `router_config`, `dispatcher` y `mailbox` cuando su `config` contiene algún
  valor de entorno.
- `amend_slf4j_config` conserva la marca de cada logger al reconstruir `pekko.loggers`.
- No cambia: los comentarios de origen y la sustitución de `user.name` por `<username>`.
- Mecanismo: `Val::holds_env`, que pone la búsqueda en el entorno y propaga la concatenación. No depende de cómo se
  describa el origen.

## Lo que sigue exponiendo valores de entorno

Ninguno de estos caminos está protegido:

- `Display` de `Deploy` (`Deploy.toString`): usa `render_concise` e imprime además `dispatcher`, `mailbox` y el router.
  Si debe ocultarlos es la pregunta Q-CFG-39 (`proposed`).
- `Config::render_concise` y `ConfigValue::render_concise`: imprimen los valores completos. Los mensajes de error no usan
  el render que oculta.
- Mensajes de error (`ConfigError` y lo que los envuelve): como los de Typesafe Config, pueden citar el valor, y su
  `{:?}` también.
- Getters (`get_string`, `get_string_list`, ...) y todo lo que devuelven: son cadenas sin marca. Los campos públicos de
  `Settings`, los accesores de `Deploy` y cualquier estructura que guarde esas cadenas las imprimen.
- Un `Deploy` construido a mano con cadenas leídas de otra configuración: su `config` no contiene la marca y `{:?}` las
  imprime.

## TDD de `Debug` y de slf4j

RED (2026-11-28), `cargo test -p rakka-actor --lib -- debug_of adding_the_slf4j` con las pruebas nuevas y el código
anterior: `test result: FAILED. 0 passed; 4 failed`. GREEN: `cargo test -p rakka-actor --lib` con `728 passed`.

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

La salida aprobada exige además el mismo stderr que la grabación, y `load_approved_differences` falla ante un caso
repetido o presente también en `not-applicable.tsv` (que tampoco admite repetidos). RED (2026-11-28):
`Ran 16 tests`, `FAILED (failures=5)`; GREEN: `OK`. Dos pruebas de caracterización, que pasaron desde el principio, fijan
el conjunto aprobado (`co-0051`, `co-0053`, `co-0054`, decisión Q-CFG-37) y que cada texto aprobado sólo difiere de la
grabación en valores entre comillas cambiados por `"<env variable>"`.

## Casos marcados

`co-0051` (`${X}s`), `co-0053` (`y = ${X}s`, `x = ${y}${y}`) y `co-0054` (`[q${X}, ${X}]`). La salida aprobada es la
grabada con sólo los valores que contienen la variable cambiados por `"<env variable>"`; comentarios de origen iguales.
Con la grabación sin marca, `recorded_config_origin_cases_match_pekko` falla en `co-0051`; marcada, pasa.
