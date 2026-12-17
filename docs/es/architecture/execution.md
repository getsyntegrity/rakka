# STR-002 — Arquitectura de ejecución conectable
Estado: límite ratificado por el Owner el 2026-12-17 (Q-X-47, issue #753). Fuente inspeccionada en `8ef338a0dc80364af362af92df4146f42c7db6c9`.

## Decisión
Rakka es dueña de la semántica de ejecución de actores; los executors aportan el mecanismo y son intercambiables. El pool de hilos nativo se mantiene como implementación inicial. Cargas distintas pueden usar executors configurados distintos. El executor se elige por configuración o inyección al construir; el reemplazo en caliente queda fuera de alcance. Siguen vigentes Pekko First (Q-X-11) y Q-X-8. M1 no depende de un segundo executor.

## Responsabilidades
Las rutas son relativas a `crates/rakka-actor/src`.

| Parte | Es dueño de | Fuente |
|---|---|---|
| Kernel de actores | Un solo turno programado por mailbox, mensajes de sistema, suspensión, supervisión, reenvío tras un turno | `actor/cell.rs:565` `register_for_execution`, `:777` `run_mailbox`, `:869` `process_mailbox` |
| Dispatcher | Generaciones de executor y su apagado, `TurnPolicy`, reloj, habitantes | `dispatch/dispatcher.rs:282`, `dispatch/turn.rs` |
| Executor | Ejecutar o rechazar un turno de mailbox o una tarea; su propio apagado | `dispatch/dispatcher.rs:20`; `ThreadPool` nativo en `:183` y `:250` |
| Scheduler | Temporizadores en su propio hilo; entrega los envíos al dispatcher por defecto | `actor/scheduler.rs:199`, `:319` |
| Runtime de I/O async | Nada hoy: `rakka-actor` no depende de ningún runtime async | `crates/rakka-actor/Cargo.toml` |

## Construcción actual
- Dispatchers por defecto e interno: `Dispatcher::start_with` (`actor/system.rs:585`, `:590`). Dispatchers configurados: una fábrica de `ThreadPool` pasada a `with_factory` (`dispatch/dispatchers.rs:167-176`).
- `with_executor` inyecta un executor sin generación posterior (`dispatch/dispatcher.rs:328`). Sólo lo alcanzan los tests, con `create_with_executor` (`actor/system.rs:548`).
- `default-executor` (a través de su fallback), `fork-join-executor` y `thread-pool-executor` dimensionan el pool nativo; cualquier otro nombre es una `ConfigurationException` (`dispatch/configured.rs:47-77`).
- El pool nativo también rechaza, con una `ConfigurationException`, un `thread-pool-executor.task-queue-size` positivo (`dispatch/configured.rs:66-69`) y un tamaño de pool de cero o menos (`:79-83`).
- Los consumidores ven `ExecutionContext::execute` (`actor/execution_context.rs:31`) e ids de dispatcher, nunca el executor.

## Mecanismos de extensión de Pekko
Las rutas son relativas a `upstream/pekko/actor/src/main/scala/org/apache/pekko/dispatch` (v2.0.0).

- `ExecutorServiceConfigurator`: la clave `executor` puede nombrar una clase (`AbstractDispatcher.scala:392`, `:410-442`).
- `MessageDispatcherConfigurator`: la clave `type` puede nombrar una clase (`AbstractDispatcher.scala:399`, `Dispatchers.scala:263-284`).
- Las generaciones de executor se reemplazan tras el apagado (`Dispatcher.scala:53-65`, `:135-139`).

rakka no tiene ninguno de los dos puntos de extensión por nombre de clase.

## Hallazgo
La costura interna parece suficiente: un executor dentro de `rakka-actor`, incluido uno sobre Tokio, podría en principio implementar `Executor` y llegar a `with_factory` sin cambiar los contratos de actor de los consumidores. Es una evaluación arquitectónica a partir del código fuente, no una implementación validada: no existe prototipo ni benchmark. La costura no es un contrato público de extensión. No se cambia el runtime ahora.

| Carencia | Tipo | Consecuencia |
|---|---|---|
| `Executor`, `Dispatcher`, `Task` y `Rejected` son privados del crate y `execute` recibe el `ActorCell` privado del crate | Necesaria sólo para un executor fuera del crate | No es posible una implementación externa |
| Nada elige un executor: dos puntos de construcción crean `ThreadPool` y la configuración sólo acepta nombres nativos | Necesaria antes de adoptar un segundo executor | La selección requiere un cambio autorizado aparte |
| El contrato siguiente no está escrito en el trait | Mejora | Quien implemente debe leer este documento y los tests |

Ninguna es una carencia de corrección del executor nativo.

## Contrato de aceptación de un executor futuro
El kernel ya da turnos serializados (`set_as_scheduled`), orden del mailbox, tratamiento de mensajes de sistema, throughput y plazo del turno, suspensión y supervisión. Un executor no debe romperlos:

- Ejecutar cada trabajo aceptado como mucho una vez y no descartarlo mientras sobreviva algún worker: un turno de mailbox perdido deja ese mailbox programado para siempre. No se garantiza que llegue a ejecutarse: hace falta que un worker quede libre, así que los trabajos que bloquean para siempre pueden detener a los encolados detrás. Tampoco es una garantía de durabilidad: el pool nativo descarta sus trabajos encolados si su último worker muere por un panic (`dispatch/dispatcher.rs:96-104`). Los turnos serializados, la aceptación de un trabajo y su ejecución son propiedades distintas.
- Rechazar de forma síncrona con `Rejected` sin ejecutar el trabajo. Lo que ocurre después depende de quién lo envió (siguiente lista).
- Mantener el contrato de rechazo ratificado que le sea aplicable.
- Ejecución en línea: el pool nativo nunca ejecuta un trabajo en el hilo que lo envía. La política de rechazo por defecto de Pekko para pools de hilos sí lo hace cuando el pool no puede aceptar una tarea y no está apagado, como con una cola acotada llena; si está apagado, lanza una excepción (`ThreadPoolBuilder.scala:316-321`). Que rakka la adopte sigue abierto (Q-DSP-1); este documento no lo exige ni lo prohíbe.
- Tolerar turnos que bloquean, como un envío a un `BoundedMailbox` lleno (Q-X-4).
- Implementar `run` para las tareas (el valor por defecto del trait rechaza) y contener sus panics; sin ningún worker, rechazar.
- Al hacer `shutdown`, terminar el trabajo aceptado y rechazar los envíos posteriores; una fábrica crea la generación siguiente y puede fallar.

Lo que rakka hace hoy ante un rechazo:

| Envío | Si se rechaza | Fuente |
|---|---|---|
| Turno de mailbox | Reintenta una vez, después publica un `Error` y devuelve el rechazo | `actor/cell.rs:579-596` |
| Tarea de `ExecutionContext` | Devuelve `RejectedExecutionException`; sin reintento | `actor/execution_context.rs:39-41` |
| Callbacks de terminación | Se ejecutan en el hilo que llama | `actor/termination.rs:93-103` |
| Envío programado | Se descarta en silencio | `actor/scheduler.rs:222-223` |

La adopción exige evidencia de equivalencia semántica: los tests de dispatch, el oráculo diferencial (Q-X-12) y los gates, sin cambios, más escenarios de terminación y apagado. Las diferencias de nombres de hilo u orden que lleguen a ser observables requieren una decisión del Owner. El apagado al terminar es aún temporal (Q-DSP-10), así que la equivalencia del apagado se juzga contra su forma final.

## Pendiente y no objetivos
Pendiente, a la espera de ADX-001: adoptar Tokio, quién crea y posee un runtime async, cómo lo comparten los turnos que bloquean y el rendimiento. Los benchmarks empiezan cuando se proponga una alternativa concreta; aquí no se afirma ninguno.

No objetivos: una dependencia de Tokio, reescribir el runtime, crates nuevos, una API pública de executors y el cambio en caliente.

## Referencias
[Principios](principles.md), [decisiones](../../decisions.md), [upstream](../../upstream.md), [STR-002](https://github.com/getsyntegrity/rakka/issues/753).
