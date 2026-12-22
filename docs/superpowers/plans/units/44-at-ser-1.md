# Spec 44 — AT-SER (1/1)

**Estado:** pendiente de decisiones propuestas. **Filas:** 3. **Tareas:** 1 (máximo 5). **Ejecutar con:** `superpowers:test-driven-development` por comportamiento y `superpowers:verification-before-completion` al cerrar.

## Alcance y exclusiones

Entra: las filas listadas en la tabla de trazabilidad (inventario `docs/inventory/actor-typed.tsv`). Exclusiones: ninguna fila se excluye; lo que no figura acá pertenece a otra spec (ver `docs/implementation-order.md`). Una exclusión sólo puede venir de una autorización explícita del Owner registrada en `docs/decisions.md`.

## Prerrequisitos

- Spec 19 `AC-SER-1` (`19-ac-ser-1.md`), por las filas AC-SER-001.2, AC-SER-002, AC-SER-013.
- Spec 25 `AT-REF-1` (`25-at-ref-1.md`), por las filas AT-REF-005, AT-REF-007.
- Spec 39 `AT-RCP-1` (`39-at-rcp-1.md`), por las filas AT-RCP-002.

Decisiones:

- Bloqueantes: ninguna.
- Propuestas aún sin decisión del Owner: `Q-T-RCP-1`, `Q-T-SER-1`, `Q-T-SER-2`, `Q-T-SER-3`.
- Regla: una fila con decisión abierta se implementa hasta donde el contrato no depende de ella y queda `partial`; nunca se cierra sobre una recomendación no aceptada.

## Estrategia de oráculo y procedencia

casos rust-anything contra Pekko 2.0.0 (JDK 17) con `oracle/` y `tools/parity/` (decisión Q-X-12); donde ningún oráculo es ejecutable, la aserción es el cuerpo del spec de Pekko portado 1:1. Todo golden lleva en su cabecera la fuente exacta (jars con SHA-1 verificado, o commit de Pekko) y el hash del script, como los goldens existentes.

## Tareas

### Tarea 1: MiscMessageSerializer para ActorRef tipado (id 24) (+2 filas)

Filas: AT-SER-001, AT-SER-002, AT-SER-003. Contratos y aserciones: `docs/inventory/contracts/typed-extended.md` (bloque de cada fila; sección **Aserciones**).

1. **RED:** por cada aserción `A#` de las filas, escribir el test que la expresa con la interfaz pública y observar que falla por la razón correcta; guardar comando y salida del fallo en la descripción del PR.
2. **GREEN:** el mínimo código de producción que lo hace pasar; guardar la salida verde.
3. **REFACTOR:** con los tests en verde; sin cambiar comportamiento.
4. Cada archivo Rust que traduzca un archivo de Pekko lleva el encabezado de `docs/upstream.md`.

## Trazabilidad contrato → aserción → validación

| Fila | Comportamiento | Equivalente Rust propuesto | Validación (fuente) | Decisiones |
|---|---|---|---|---|
| AT-SER-001 | MiscMessageSerializer para ActorRef tipado (id 24) | trait MessageSerializer con ActorRefCodec; solo si se implementa serializacion… | actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/internal/ActorRefSerializat… | Q-PATH-7, Q-T-SER-1 |
| AT-SER-002 | ServiceKeySerializer (id 26) | Serializer de ServiceKey con (type_name, id). | actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/internal/receptionist/Servi… | Q-T-RCP-1, Q-T-SER-1, Q-T-SER-2 |
| AT-SER-003 | Serializacion Java de ActorRef (SerializedActorRef + currentSystem) | Sin equivalente (serializacion Java); Q-T-SER-3 propone no portar o equivalente serde. | actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/internal/ActorRefSerializat… | Q-PATH-7, Q-T-SER-3 |

## Gates y criterio de cierre

```bash
cargo fmt --all --check
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo llvm-cov --workspace --lcov --output-path target/lcov.info   # cobertura de líneas nuevas o modificadas >= 90 %; reportar comando, resultado y líneas no cubiertas con motivo
```

La spec se cierra únicamente cuando: (1) todos los gates pasan; (2) cada aserción `A#` de cada fila tiene un test que se observó fallar y luego pasar; (3) la cobertura de líneas nuevas o modificadas es >= 90 % y está documentada; (4) las columnas `impl` y `validation` del inventario reflejan lo demostrado (`partial` si queda una decisión abierta o una diferencia); (5) las diferencias observables respecto de Pekko están anotadas con su `Q-`. Tests verdes no equivalen a paridad.

## Siguiente

Spec 45 `AT-DLV-1` (`45-at-dlv-1.md`).
