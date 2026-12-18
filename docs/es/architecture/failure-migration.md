# STR-003 — Migración al modelo nativo de fallos
Estado: los 35 slices medidos son la línea base de planificación aceptada por el Owner el 2026-12-18 (Q-X-62, Q-X-67, [ADR-0002](../adr/0002-native-failure-model.md)), no un compromiso fijo de implementación; el trabajo de producción necesita todavía su propia autorización. Es parte de la ruta crítica de M1, no una iniciativa aparte. Contado en `6c73965c924c7ccad78cafaa07d07d7a951739e4` con búsquedas de texto.

## Objetivo
Eliminar la semántica de excepciones de la JVM, no renombrar `Throwable` a `Failure`. `Failure` es sólo para la ejecución y la supervisión de actores. Cualquier otra frontera devuelve un error de su propio dominio, y un panic nunca sustituye a un error devuelto.

## Inventario
Cada línea de producción que nombra `Throwable` y cada llamada a los otros tres mecanismos están en [el inventario](../../inventory/native-failure-inventory.tsv), agrupadas por slice, dominio y destino.

| Mecanismo | Producción | Tests unitarios | Tests de integración | Ejemplos |
|---|---|---|---|---|
| Líneas con `Throwable`, importaciones incluidas | 173 | 204 | 312 | 91 |
| `throw` | 13 | 36 | 88 | 28 |
| `catch_unwind` | 35 | 12 | 4 | 6 |
| `resume_unwind` o `panic_any` | 5 | 3 | 11 | 5 |

- Regla de conteo del TSV: fuera de comentarios, archivos de tests y módulos de tests, `reference` cuenta una vez cada línea que nombra `Throwable`, importaciones incluidas (`WITH-FILE`), y las otras tres columnas cuentan las llamadas. Sus totales son la columna "Producción".
- Por eso el TSV omite las líneas fuera de `actor/fault.rs` que deciden por clase de la JVM sin nombrar el tipo. Son todas éstas, con el slice que sustituye a cada una: NF-5 `actor/supervision.rs:39-53`; NF-8 `actor/cell.rs:219`, `:223`, `:238`, `:716`; NF-11 `actor/termination.rs:126`; NF-13 `actor/scheduler.rs:541`, `:545` y la lista de `:595`; eliminación, `actor/cell.rs:714`, `:1133`. Las cubre el criterio 3 de la aceptación.
- `rakka-actor-typed` no tiene ninguno.
- Los `catch_unwind` son 35, como dice ADR-0002. Una cuenta posterior de 34 salió de un filtro que cortaba `dispatch/dispatcher.rs` en su primer elemento exclusivo de tests y perdía la línea 217.
- Ninguno de los 35 existe sólo para atrapar un `throw` del runtime: 24 contienen código del usuario o una tarea, 3 protegen la liberación de un valor y 8 terminan una limpieza. Todos se quedan; lo que desaparece es la búsqueda de un `Throwable` en la carga.
- De los 5 `resume_unwind`, 4 continúan el panic de una limpieza y se quedan. El quinto es `throw`.

## Dominios
| Dominio | Hoy | Destino |
|---|---|---|
| Ejecución y supervisión de actores | hooks, `Props`, deciders, `SupervisorHooks`, mensajes de sistema, estado de la celda | `Failure` |
| Logging | `LoggingAdapter`, `MarkerLoggingAdapter` | una causa que imprimir, `&(dyn Error + 'static)`; un `Failure` entra con `as_error()` |
| Eventos de error | una causa y una frase que puede contener un nombre de clase | la causa y qué hacía el runtime, como datos |
| Scheduler | `close()`, tareas internas, receive timeout | errores tipados de rechazo y de cierre; el panic de una tarea se informa |
| Dispatcher y colas del usuario | tareas del pool, fallos de la cola, dispatcher corrupto | se contienen y se informan; la invariante rota es un `panic!` ordinario |
| `ExecutionContext` | `Result<(), Throwable>` | rechazo tipado del executor |
| Terminación | `TerminationFuture`, callbacks tardíos | error de terminación tipado |
| Contexto del actor y creación del sistema | `watch`, `unbecome`, `actor_of`, guardianes | errores tipados, con `?` |
| `ByteStringBuilder` | `throw` en `temporary` y `result` | un panic ordinario, como un índice o una aserción de Rust |

## Slices
Criterios comunes: como mucho 400 líneas efectivas, RED visto antes de GREEN, ninguna grabación editada, replay sin diferencias nuevas, cobertura de al menos 95 % por crate, revisión independiente y certificación externa antes de integrar. "Existentes" cuenta las líneas de hoy que cambian, dos veces, más los `Ok(())` que se añaden; está medido y es un límite inferior. "Tamaño" es el diff previsto.

| Slice | Contenido | Necesita | Existentes | Tamaño |
|---|---|---|---|---|
| NF-1 | `Failure`, `FailureKind`, liberación iterativa, tests en ejecución de 100 000 eslabones sobre una pila de 128 KiB | — | 0 | 595 |
| NF-2 | `Actor` nativo, `Handled`, puente desde el trait antiguo; la celda llama sólo al nativo | NF-1 | 14 | 380 |
| NF-3 | `Props::try_new`, behaviors falibles | NF-2 | 4 | 200 |
| NF-4 | Los mensajes de sistema y el estado de la celda guardan `Failure`; `is_same` hasta el abuelo | NF-2 | 56 | 300 |
| NF-5 | Deciders | NF-4 | 10 | 250 |
| NF-6 | Los `SupervisorHooks` devuelven `Result`; 14 implementaciones | NF-5 | 28 | 250 |
| NF-7 | Lo que produce el runtime: kill, pacto de muerte, inicialización, panic, invariante rota; directivas por defecto y escalado por defecto | NF-6, Q-SUP-20 | 46 | 300 |
| NF-8 | Los eventos llevan como datos la causa y lo que se estaba haciendo | NF-7 | 22 | 320 |
| NF-9 | El arnés del oráculo escribe los nombres y textos de Pekko desde valores públicos | NF-8 | 0 | 320 |
| NF-10 | Loggers y `notify_log` | NF-1 | 70 | 150 |
| NF-11 | Terminación y sus callbacks | NF-8, Q-SCH-15 | 14 | 220 |
| NF-12 | `ExecutionContext` y rechazo del executor | NF-8 | 79 | 200 |
| NF-13 | Scheduler: tareas internas, `close()`, receive timeout | NF-11, Q-SCH-15, Q-SCH-16 | 104 | 330 |
| NF-14 | Scheduler: fallo del hilo del timer | NF-13 | 92 | 200 |
| NF-15 | Dispatcher: tareas del pool, colas del usuario, invariante rota | NF-12, Q-MBX-17 | 4 | 200 |
| NF-16 | `watch` (73 llamadas), `unbecome`, `actor_of`, guardianes | NF-12 | 156 | 330 |
| NF-17 | `ByteStringBuilder` | NF-8 | 28 | 80 |
| NF-18 a NF-31 | 14 slices, cada uno con 270 líneas medidas como mucho: 9 de tests de integración (2261), 2 de tests unitarios (535), 3 de ejemplos (714) | NF-3, NF-9, Q-X-65 | 3510 | 3510 o más |
| NF-32 a NF-35 | Eliminación: `fault.rs` (909 líneas), el trait antiguo y su puente (unas 180), tests exclusivos de `Throwable` (169) | todos | 1260 | 1260 |

- 35 slices y unas 9150 líneas, frente a 20 y 5750. La diferencia son las fronteras que la línea base no incluía y la eliminación: los borrados cuentan, así que sólo `fault.rs` necesita tres slices.
- Las 387 implementaciones de `Actor` tienen 323 `receive` y 303 hooks. Cada archivo se migra una vez, porque ambos traits, los deciders y los campos de los eventos conviven hasta la eliminación.
- Un slice que superaría 400 líneas se divide antes de su revisión y se actualiza esta tabla. Los más probables son NF-4, NF-8 y NF-16.
- El slice de ejemplos que migra `scenario.rs` también saca del replay a `ie-create-restart` e `ie-create-resume` (Q-X-65). Hasta entonces ambos se reproducen como hoy. El slice mide como mucho 270 líneas y tiene espacio para esto, así que la línea base sigue en 35 slices. Una fila en `cases/not-applicable.tsv` no basta; en el mismo commit:
  - el arnés rechaza las dos entradas con el error explícito que `tools/parity/replay_lib.py` ya exige: salida 2, nada en stdout, "outside the API domain" en stderr;
  - `recorded_pekko.rs` espera ese rechazo en su test de escenarios, y su test de rutas deja de exigir que toda fila sea un caso de `path-from-string`.
- Cada uno de NF-11 a NF-15 empieza por la API de su frontera, que ADR-0002 dejó diferida, y presenta al Owner cualquier divergencia nueva.

## Transición
- El trait antiguo conserva su ruta y una única implementación genérica lo adapta. No hay hooks `try_*`.
- Sólo el puente convierte entre `Throwable` y `Failure`. Para `Failure` el valor antiguo es un error de usuario más: ni lo nombra ni lo expone.
- Mientras exista el puente, sólo él responde la directiva por defecto de un valor antiguo que no es una `Exception`. Desaparece con la eliminación, igual que las ramas de interrupción de la celda, que sólo alcanza un valor antiguo.
- Desde NF-2 ningún slice añade un actor del modelo antiguo, y la cuenta de implementaciones antiguas nunca sube.

## Aceptación de la eliminación
Todo esto se cumple en un mismo commit, en el build por defecto:
1. `Throwable`, `throw`, `throwable_of`, el trait antiguo y el puente no existen, con ningún nombre ni reexportación.
2. `panic_any` no está en producción, y cada `resume_unwind` continúa una carga atrapada en la misma función.
3. Ninguna decisión lee un nombre de clase ni una lista de nombres: nada equivale a `is_a`, `with_superclasses`, `NoStackTrace` ni a las listas de fatales.
4. `Failure` sólo es público en hooks, behaviors, `Props`, deciders, `SupervisorHooks`, `resume_child`, `restart_child`, el mensaje `Failed` y la causa de un evento.
5. Cualquier otra función pública falible devuelve un error de su dominio. Los nombres que conservan los tipos de Q-X-66 y Q-X-68 están listados abajo y no aumentan.
6. Cada `catch_unwind` está en el inventario con su categoría, y un test entra en panic ahí.
7. Ningún error devuelto se convierte en panic para cruzar una frontera. Sólo un panic real da `FailureKind::Panic`, y por defecto reinicia (Q-X-60).
8. Los módulos nativos no se refieren al arnés del oráculo, donde viven los nombres y textos de Pekko. No existe ninguna feature `__jvm-compat` (Q-X-64).
9. El replay del runtime en Rust sobre todas las grabaciones no tiene ninguna diferencia sin fila y decisión, y no se editó ninguna grabación. La compatibilidad sólo se declara completa con este resultado; un modelo de las grabaciones no lo sustituye.
10. Para cada variante de cada tipo de fallo nativo, quien revisa nombra un productor en producción y su condición de dominio. Una variante sin productor se elimina, salvo que una decisión la nombre como excepción (Q-SCH-15 nombra una: `CloseError::Stopped`, hasta S-B1).

Los criterios 1, 2, 3 y 8 se comprueban con búsquedas sobre `crates/*/src`; 4 y 5, sobre la documentación pública; 6 y 10, los comprueba quien revisa contra el inventario.

Plazo, sin cambios: la eliminación cierra antes del primer slice de supervisión de Typed (filas AT-SUP), del cierre de M1 o de cualquier release, lo que ocurra primero.

## Ruta crítica de M1
- NF-1 y NF-2 van antes de Stash, y ninguna decisión abierta los bloquea.
- NF-3 a NF-8 van antes del adaptador de Typed, que necesita las causas y los deciders.
- El resto queda fuera de la ruta hasta su plazo y puede ocupar el tiempo del segundo implementador.

## Stash
AC-MBX-016 se reanuda inmediatamente después de integrar NF-2 (Q-MBX-24). Nada más bloquea su núcleo sobre un deque no acotado. NF-1 solo no basta, porque `ctx.stash()?` necesita un `receive` que devuelva `Result`.

| En el worktree en pausa | Tratamiento |
|---|---|
| Almacenamiento por instancia, unstash inverso, limpieza al terminar la instancia, texto del envelope, grabaciones `mb-0052` y `mb-0053` | Se conserva |
| `throw` en `stash`, sus tests sobre el trait antiguo | Se sustituye por `StashError` y actores nativos |
| `Option<Envelope>`, `NULL_ENVELOPE_TEXT` | Se elimina |
| Caso `mb-0054` | Pendiente de grabar en la JVM; después, diferencia autorizada (Q-MBX-24) |

Se preserva en el commit local `8f5b9051` de `slice/mbx-016-stash-core`, nunca compilado, publicado ni integrado. El slice nuevo parte de la rama de integración, donde Q-MBX-23 ya está registrada: parte (a) sustituida, parte (b), el texto del envelope, vigente.

## Iniciativa diferida: nombres Java de los errores de dominio
Q-X-66 la separa de esta migración, y no bloquea M1. Q-X-68 la amplía de once tipos a todos los verificados: los 25 tipos de error públicos de `rakka-actor` cuya API devuelve o imprime el nombre de una clase de la JVM.

| Dónde aparece el nombre | Tipos |
|---|---|
| `java_class()` o `java_name()`: 20 | los once de Q-X-66: `ByteStringError`, `SerializationError`, `ClassNotFoundError`, `ErrorClass`, `ConfigErrorKind`, `SettingsError`, `VersionError`, `UnsupportedPekkoVersion`, `IteratorRemoveError`, `PekkoException`, `ConfigurationException`; y nueve de `actor/errors.rs`: `MalformedUrlError`, `NumberFormatError`, `IllegalArgumentError`, `UnsupportedOperationError`, `IllegalStateError`, `InvalidActorNameError`, `AddressParseError`, `FromStringError`, `ChildError` |
| `simple_class_name()`: 2 | `DeployerError`, `actor::CreateError` |
| Sólo en un texto: 3 | `ActorError` y `ConfigError`, en `Display`; `ConfigurationError`, en `cause()` |

- Ya se devuelven como `Result` y nada desenrolla la pila con ellos. Los internos `MailboxSelectionError` y `DispatcherError`, que escriben el texto de algunas causas, van con ellos.
- Fuera de alcance: los nombres que son valores de configuración o el origen de un evento, como la clase de un mailbox.
- Dependencias: NF-9, que decide dónde viven los nombres, y una decisión del Owner sobre Q-UTIL-17 para `PekkoException` y `ConfigurationException`.
- Aceptación: ninguno de los 25 devuelve ni imprime el nombre de una clase de la JVM en el build por defecto, `SerializationError` tiene variantes tipadas en lugar de una clase dada como texto, y el replay no cambia.
- Hito, aceptado por el Owner: antes del primer release. Empieza después de la eliminación.

## Riesgos
- Entre NF-2 y NF-35 conviven dos modelos; el puente es el único lugar donde se encuentran.
- "Existentes" no ve las líneas reformateadas ni los tipos de test nuevos, así que algún slice de NF-18 a NF-31 puede tener que dividirse.
- Un renderizador en el arnés podría ocultar un defecto: sólo puede leer valores públicos, y las directivas, el orden y los estados se siguen comparando sin él.

## Referencias
[ADR-0002](../adr/0002-native-failure-model.md), [principios](principles.md), [decisiones](../../decisions.md), [Platform Ready](../../platform-ready.md).
