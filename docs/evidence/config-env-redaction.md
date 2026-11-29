# Redacción de valores de variables de entorno (AC-UTIL-002.5, Q-CFG-37)

## Instrucción del Owner

2026-11-28, transmitida por el agente coordinador; Q-CFG-37 está registrada en `owner-decisions.tsv`:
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
- Oculto en `Display` de `Deploy` (Q-CFG-39): ver abajo.
- `amend_slf4j_config` conserva la marca de cada logger al reconstruir `pekko.loggers`.
- No cambia: los comentarios de origen y la sustitución de `user.name` por `<username>`.
- Mecanismo: `Val::holds_env`, que pone la búsqueda en el entorno y propaga la concatenación. No depende de cómo se
  describa el origen.

## `Display` de `Deploy` (Q-CFG-39)

Instrucción del Owner del 2026-11-28, transmitida por el agente coordinador y registrada en `owner-decisions.tsv`:
«Autorizo redactar los secretos en Display de Deploy como diferencia semántica explícita respecto de Pekko por razones de seguridad. Condiciones: Reutilizá el mecanismo de protección de secretos de Config, evitando duplicar lógica. Conservá la procedencia sensible de los valores, incluyendo interpolaciones parciales y anidadas. No ocultes indiscriminadamente valores no sensibles. No modifiques los getters ni los valores efectivos utilizados por los actores. Registrá la decisión en owner-decisions.tsv, con alcance, justificación y evidencia. Incorporá pruebas de regresión mediante TDD. El oráculo debe reconocer exclusivamente esta diferencia aprobada. Cualquier otra divergencia debe seguir fallando.»

- Mecanismo: la misma marca `Val::holds_env` y el mismo texto `HIDDEN_ENV` que el render que oculta; el render compacto
  recibe sólo la opción de ocultar. `Config::render_concise` no cambia.
- Procedencia: `Deploy::new` marca `dispatcher`, `mailbox` y router cuando son el valor de la clave del mismo nombre de su
  `config` y ese valor contiene una variable; `with_fallback` y `with_tags` conservan la marca del lado del que sale cada
  cadena.
- Sin variables, el texto es el de Pekko. Getters, valores efectivos y la igualdad de `Deploy` no cambian.
- Oráculo: `co-0064` (solo) y `co-0065` (parcial y anidado) son diferencia aprobada, con la salida exacta derivada de la
  grabación; `co-0066` (sin variables) coincide byte a byte. El resto de casos grabados no cambia.
- RED (2026-11-28), `cargo test -p rakka-actor --lib -- display_of_a_deploy a_deploy_keeps` con el código anterior:
  `FAILED. 0 passed; 3 failed`. GREEN: `731 passed` en `--lib` (una cuenta esperada del test estaba mal y se corrigió).

## Deuda de seguridad: lo que sigue exponiendo valores de entorno

Instrucción del Owner: «Respecto de los getters, mensajes de error y otras representaciones de diagnóstico, identificá posibles exposiciones de secretos y registralas como deuda de seguridad. No introduzcas cambios adicionales sin autorización.»

Identificado y no cambiado:

1. Getters (`get_string`, `get_string_list`, `get_value`, ...): cadenas sin marca.
2. Campos públicos de `Settings` y accesores de `Deploy` (`dispatcher`, `mailbox`, `router_config`, `tags`), y el `{:?}`
   de `RouterConfig` o de cualquier estructura que guarde esas cadenas.
3. `Config::render_concise` y `ConfigValue::render_concise`.
4. Mensajes de error: `ConfigError` (citan el valor, como Typesafe Config), `DeployerError`, `SettingsError`, sus
   `Display` y `{:?}`; las `ConfigurationException` de `dispatch/mailboxes.rs`, que citan identificadores leídos de la
   configuración.
5. Nombre de usuario: sólo `render_with_redactions` sustituye `user.name`; `{:?}`, `Display` de `Deploy` y
   `render_concise` lo imprimen.
6. Un `Deploy` construido a mano con cadenas leídas de otra configuración o de una clave de otro nombre: `Display` las
   imprime.
7. La lista no sale de una auditoría exhaustiva de todos los tipos que guardan texto de configuración.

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
el conjunto aprobado (`co-0051`, `co-0053`, `co-0054`, decisión Q-CFG-37; `co-0064`, `co-0065`, decisión Q-CFG-39) y que
cada texto aprobado sólo difiere de la grabación en valores que contienen la variable cambiados por `<env variable>`.

## Casos marcados

`co-0051` (`${X}s`), `co-0053` (`y = ${X}s`, `x = ${y}${y}`) y `co-0054` (`[q${X}, ${X}]`). La salida aprobada es la
grabada con sólo los valores que contienen la variable cambiados por `"<env variable>"`; comentarios de origen iguales.
Con la grabación sin marca, `recorded_config_origin_cases_match_pekko` falla en `co-0051`; marcada, pasa.

`co-0064` y `co-0065` (`Display` de `Deploy`, Q-CFG-39) son los otros dos marcados; `co-0066` es el control sin variables
y no está marcado.
