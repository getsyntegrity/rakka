# Ajustes de la rueda del scheduler que Pekko acepta y no puede ejecutar (AC-SCH-008.1, Q-SCH-6, Q-SCH-7)

## Decisión del Owner

Q-SCH-6 (opción A) y Q-SCH-7 están aceptadas en `docs/decisions/owner-decisions.tsv`: Rakka rechaza `ticks-per-wheel <= 0` y un
`shutdown-timeout` negativo al validar la configuración, antes de construir la rueda y su hilo, con un error que nombra la clave y
el valor. No hay conversión ni recorte silencioso. La recuperación del hilo del timer (AC-SCH-015) es independiente.

## Comportamiento observado de Pekko 2.0.0 (oráculo, grabaciones sc-0022, sc-0023, sc-0024)

- `ticks-per-wheel = 0` y `-2147483648` (`(t & (t - 1)) == 0` los deja pasar): la rueda queda sin buckets, el hilo del timer falla
  con `ArrayIndexOutOfBoundsException` en `LightArrayRevolverScheduler.scala:341` y se reinicia sin fin (`:308-326`). La tarea sin
  retardo se ejecuta, la de 50 ms nunca; el sistema arranca y termina.
- `shutdown-timeout = -1s`: las tareas se ejecutan; `close()` falla con `TimeoutException` (`:188-199`, `Await.result` con el timeout negativo).
- La sonda no escribe el stderr del hilo (en el oráculo no oculto son unos 45 MB en 3 s): las grabaciones no tienen stderr.

## Comportamiento autorizado de Rakka

`ActorSystem::create_from_config` falla con `IllegalArgumentException`: `requirement failed: ticks-per-wheel must be greater than 0,
but is [0]` (y `[-2147483648]`), `requirement failed: shutdown-timeout must not be negative, but is [-1000] ms`.

## Verificación

Las grabaciones originales de Pekko no se tocan; el replay las marca APPROVED DIFFERENCE por las filas de `cases/approved-differences.tsv`
(`expected_stdout` es la salida de Rakka). Un cambio de salida de Rakka, o una grabación que coincida con ella, falla. Los casos
SCH-CF-01 y SCH-CF-02 (potencia de dos, tick-duration y límite de retardo) coinciden byte a byte con Pekko.
Tests: `tests/classic_scheduler_settings.rs` y los de `actor/scheduler_settings.rs`.
