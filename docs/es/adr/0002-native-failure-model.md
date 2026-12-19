# ADR-0002 — Modelo nativo de fallos y supervisión
Estado: aceptado por el Owner el 2026-12-18 (Q-X-58 a Q-X-62, Q-MBX-24). Es la parte de fallos de STR-003 (adaptación JVM/Rust) dentro de M0.1 y ninguna implementación empieza sin una autorización aparte. Corregido el mismo día tras una revisión independiente, sin cambiar ninguna de las seis decisiones y enmendado por Q-X-63 a Q-X-67, Q-SUP-20, Q-SUP-21, Q-SCH-15 y Q-SCH-16. Fuente inspeccionada en `6c73965c924c7ccad78cafaa07d07d7a951739e4`; las rutas Rust son relativas a `crates/rakka-actor/src` y las de Pekko a `upstream/pekko/actor/src/main/scala/org/apache/pekko/actor` (v2.0.0).

## Contexto
Pekko First (Q-X-11) fija el contrato observable, no el mecanismo de la JVM. Antes de STR-003 un actor fallaba desenrollando la pila con un `Throwable` (`actor/fault.rs:620`), los hooks no devolvían nada y `receive` devolvía `bool` (`actor/props.rs:54-142`), y los deciders comparaban nombres de clase de la JVM (`actor/supervision.rs:33-60`). En producción había 13 llamadas a `throw`, 35 `catch_unwind` y 5 `resume_unwind`. No hay ningún release publicado.

## Decisión
| Tema | Decisión | Id |
|---|---|---|
| Canal | Un fallo recuperable es un valor devuelto en `receive`, behaviors, `unhandled`, hooks de ciclo de vida, `SupervisorHooks` y fábricas falibles. `Handled` sustituye a `bool`. Un panic se aísla en la frontera de la celda y nunca es un canal | Q-X-58 |
| Valor | `Failure` con un `FailureKind` no exhaustivo; los errores del usuario entran con `?` | Q-X-59 |
| Panic | La directiva por defecto de `FailureKind::Panic` es Restart | Q-X-60 |
| Vista JVM | Una vez eliminado el trait antiguo, `Throwable` no existe en el build por defecto. Los nombres y textos de la JVM viven sólo en el arnés del oráculo, y ningún módulo nativo depende de él | Q-X-61, Q-X-63, Q-X-64 |
| Transición | Un solo trait `Actor`, cambiado en su lugar en una única refactorización coordinada de seis bloques, sin segundo trait ni puente. `Throwable` desaparece antes del primer slice de supervisión de Typed, del cierre de M1 o de cualquier release, lo que ocurra primero. Plan: `architecture/failure-migration.md`. Sustituye los dos traits de Q-X-62 y los 35 slices de Q-X-67 | Q-X-62, Q-X-67, Q-X-69, Q-X-70 |
| Stash | `StashError`, sin envelope nulo | Q-MBX-24 |

```rust
pub struct Failure(Arc<Inner>); // Clone, Send, Sync; does not implement Error
#[non_exhaustive]
pub enum FailureKind {
    Recoverable, Unrecoverable, Killed,
    Panic { message: Option<String> },
    DeathPact { dead: ActorRef },
    Initialization { actor: ActorRef, phase: InitializationPhase, cause: Failure },
}
#[non_exhaustive]
pub enum InitializationPhase { Creation, PreRestart { original: Failure, message: Option<MessageType> }, PostRestart { original: Failure } }
pub struct MessageType(TypeId); // Copy, opaque, with is::<T>(): the type of the message, never the message
impl<E: Error + Send + Sync + 'static> From<E> for Failure { /* Recoverable */ }
// Failure: kind(), downcast_ref::<E>(), as_error(), is_same(), unrecoverable(e), from_boxed(e)

#[must_use] pub enum Handled { Yes, No }
fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure>;
fn pre_restart(&mut self, ctx: &mut ActorContext, reason: &Failure, msg: Option<&AnyMessage>) -> Result<(), Failure>;
// pre_start, post_stop, post_restart and unhandled also return Result<(), Failure>
pub fn try_new<A: Actor>(f: impl Fn(&mut ActorContext) -> Result<A, Failure> + Send + Sync + 'static) -> Props;
pub type Decider = Arc<dyn Fn(&Failure) -> Directive + Send + Sync>; // SupervisorHooks::decide returns Result
```

## Representación
Un prototipo de sólo compilación fuera del repositorio (`rakka-pending-2026-12-18/str-003-native-failure/prototype`, rustc 1.100.0) aceptó la forma propuesta y rechazó diez controles negativos. No se ejecutó: no hay tiempos ni evidencia en ejecución. Es anterior a `MessageType`, que no se ha compilado.

| Pregunta | Resultado |
|---|---|
| `From` genérico y `Error` en el mismo tipo | Excluyentes (E0119). Gana el `From` genérico, porque sin él todo error de otro crate necesita `map_err` (E0277) |
| Interoperabilidad | `as_error()` da un eslabón de `source()` y `Failure` se convierte en `Box<dyn Error + Send + Sync>`; un error en caja entra con `from_boxed`, no con `?` (E0277) |
| Downcast | Por tipo exacto, también sobre el fallo original de un reinicio; no atraviesa envoltorios, que un decider recorre con `source()` |
| Propiedad | Los errores del usuario deben ser `Send + Sync + 'static`. Clonar comparte una asignación, mientras que `Throwable` copia toda la cadena, e `is_same` da la identidad que conserva un escalado |
| Tamaño y asignaciones | Una palabra; `Result<(), Failure>` ocupa una y `Result<Handled, Failure>` dos. Dos asignaciones al producir un error no vacío, ninguna en el éxito |
| Tipo de error asociado, o retorno `impl Trait` | Rechazados: la celda no puede guardar un `dyn Actor` (E0191, E0038) |

## Clasificación
| `FailureKind` | Pekko 2.0.0 | Directiva por defecto | Datos conservados |
|---|---|---|---|
| `Initialization`, toda fase | `ActorInitializationException` y sus dos subtipos | Stop | actor, causa, fallo original y, en `PreRestart`, el tipo del mensaje |
| `Killed` | `ActorKilledException` | Stop | — |
| `DeathPact` | `DeathPactException` | Stop | actor muerto |
| `Recoverable` | cualquier otra `Exception` | Restart | error del usuario |
| `Unrecoverable` (Q-SUP-20): las estrategias por defecto no lo cubren. Se declara con `unrecoverable(e)`, nunca con `?`; el runtime lo usa para sus invariantes rotas | un `Throwable` que no es `Exception` | Escalate, también con la estrategia de parada | error tipado |
| `Panic` | sin equivalente; se trata como una `RuntimeException` | Restart | mensaje |

Los deciders propios comparan `kind()` o `downcast_ref`, y comparar `Initialization { .. }` cubre sus subtipos, como en Pekko. Los deciders siguen siendo totales: la directiva que Pekko aplica donde un decider no está definido (`FaultHandling.scala:371`) la escribe el autor. Un decider que puede fallar se escribe como `SupervisorHooks::decide`; su fallo es del supervisor, como hoy. Los helpers por lista de clases de AC-SUP-012 no tienen forma nativa; esa fila decide su adaptación en su propio slice.

Divergencia aprobada (Q-SUP-22): en Pekko una excepción del usuario que extiende `ActorInitializationException`, `ActorKilledException` o `DeathPactException` detiene a su actor con el decider por defecto. Un error de Rust no puede extender un `FailureKind`, así que un error del usuario es siempre recuperable y el decider por defecto lo reinicia; quien quiera la parada escribe un decider. Lo muestran dos grabaciones, `cl-init-subtype-stops` y `cl-init-subtype-cause`, que se reproducen con el decider de su escenario, en el arnés del oráculo. El decider por defecto nativo se prueba sin él.

Un panic reinicia al hijo, como hoy (`tests/classic_throwable_classification.rs:133`), y lo detiene con la estrategia de parada, también como hoy. Los defectos que informa un panic de Rust (índice, aritmética, valor ausente) son `RuntimeException` en Pekko y reinician. Se consideró y se rechazó Escalate: un `unwrap` en un actor de nivel superior haría fallar a `/user` y terminaría todo el sistema, como muestra la línea 156 de ese archivo para un `Error`, contra el aislamiento que motivó Q-X-5. Una estrategia que quiera escalar compara `kind()`.

Un panic conserva sólo su texto, cuando el payload es un `&str` o un `String`. Cualquier otro tipo de payload se descarta, `message` es `None` y `downcast_ref` no encuentra nada: es lo que el runtime hace hoy (`actor/cell.rs:115-127`), así que no es una divergencia nueva. El único payload que hoy se lee por tipo es `Throwable`, el canal antiguo que sustituyen Q-X-58 y Q-X-62. Un fallo que un decider deba reconocer por tipo se devuelve como un `Err`.

## Mensaje de un pre_restart fallido
- Pekko conserva el mensaje en `PreRestartException`, pero su texto usa sólo la clase del mensaje, o `None` si no lo hay (`Actor.scala:225-236`). `PostRestartException` no nombra ningún mensaje. El fallo va al event stream y nunca a un decider (`dungeon/FaultHandling.scala:101-108`). Rakka escribe hoy el mismo texto a partir del tipo del mensaje (`actor/cell.rs:203-215`, `:1164-1179`) y no conserva el mensaje (`actor/fault.rs:86`).
- Ocho grabaciones contienen ese texto: `mr-stop-throws`, `xp-pre-restart-original`, `rc-ctor-and-hook-fail`, `rt-class-in-restart`, `tc-pre-restart`, `he-pre-restart`, `ie-pre-restart` y `cm-hook-error-class`. Entre todas nombran una cadena, `Kill`, `ReceiveTimeout`, `Failed` y la ausencia de mensaje. Sin este dato no se podrían reproducir.
- El mínimo es, por tanto, si había un mensaje, y su tipo. `MessageType` guarda el `TypeId` del valor que está dentro del `Arc`, leído cuando falla el hook. El mensaje en sí no se conserva, como hoy: ninguna grabación lo lee desde el fallo, y prolongaría la vida de datos del usuario. En Pekko un suscriptor puede leerlo y entra en la igualdad; esa diferencia conocida es Q-SUP-10, todavía propuesta, que este ADR ni responde ni amplía.
- La tabla de nombres de la JVM convierte los tipos conocidos en los nombres de clase de hoy y cualquier otro en `?` (Q-CELL-6). La tabla nativa da los nombres Rust de esos mismos tipos y `?` para el resto, porque un `dyn Any` no lleva nombre. Toda conversión entre los dos modelos lleva este dato, de modo que las ocho grabaciones se reproducen sin cambios en cada slice.

## Qué hace NonFatal
- En Pekko es conducta, no texto: decide si un fallo se supervisa (`dungeon/FaultHandling.scala:353-359`). Lo que rechaza sale del actor y llega al handler de errores no capturados, que lo registra, termina la JVM o termina el sistema (`ActorSystem.scala:875-900`).
- `InterruptedException` es una tercera ruta: se supervisa, pero envuelta, y durante la creación marca al actor como fallado fatalmente (`ActorCell.scala:678`).
- Es independiente del decider: `AssertionError` es no fatal y escala; `InterruptedException` es fatal y es una `Exception`. `NoStackTrace` es otra cosa, y afecta al texto y a los deciders que preguntan por ella (Q-CELL-11).
- En rakka, `is_fatal` no tiene ningún consumidor en el runtime, pero la interrupción se trata en `actor/cell.rs:956` y `:1133` y en `actor/termination.rs:126`, y el scheduler deja de cerrar según su propia lista de fatales (`actor/scheduler.rs:541`, `:595`). A esas ramas sólo llega un `Throwable` y ningún código de producción produce una interrupción, así que desaparecen con el trait antiguo; no hay una variante nativa para ella (Q-X-65). Una tarea que termina el cierre del scheduler lo dice con un valor (Q-SCH-15), y la lista de fatales se elimina (Q-SCH-16). `isFatal`, `isNonFatal` y `sneakyThrow` no tienen forma nativa: desaparecen con `Throwable`, AC-JAPI-005.3 pasa a no aplicable al modelo nativo y se conservan sus 78 veredictos grabados, que no son casos del replay (Q-SUP-21).
- No hay un kind nativo para esto: un abort, un desbordamiento de pila o la memoria agotada terminan el proceso y no se pueden supervisar (Q-SUP-6). `Unrecoverable` no es un error fatal del proceso: sólo dice quién puede reparar el fallo.

## Semántica que no cambia
- Un `Err` y un panic aislado entran por el mismo camino: suspender, informar al supervisor, conservar el mensaje actual (`actor/cell.rs:914-958`).
- El escalado pasa el mismo fallo (`:1328`); la supervisión conserva al causante y las cuentas de suspensión.
- Falla `pre_restart`: se publica y el reinicio sigue. Falla la fábrica o `post_restart`: fallo fatal del actor, se informa al supervisor, `pre_restart` no vuelve a ejecutarse y un Resume posterior reinicia (`:1345-1430`, `:1563`).
- Falla `post_stop`: se publica y la terminación se completa (`:1600`). Falla una estrategia: el supervisor falla con ese fallo (`:1231`). No se puede reiniciar a un superviviente: se publica y siguen los demás (`:1551`).
- Falla el propio manejo de un fallo: parada de emergencia, sin preguntar al supervisor (`:962`).
- Una cadena de cualquier longitud se libera, se muestra y se recorre sin un marco de pila por eslabón, también a través de errores del usuario que guardan un `Failure`. El prototipo encola las liberaciones anidadas por hilo, sin `unsafe`, pero no lo demuestra: deben hacerlo tests en ejecución sobre una pila pequeña.
- Los fallos conservan referencias fuertes a los actores que nombran, como hoy.

## Diagnóstico
- Nativo: `Display` es el texto del error; los eventos muestran antes su nombre de tipo Rust; `source()` da el resto. El texto no es un contrato estable: los tests comprueban `kind()` y tipos. Ningún elemento público de `Failure` nombra una clase de la JVM.
- JVM: el arnés del oráculo escribe los nombres de clase y los textos de Pekko desde los valores públicos del evento. El runtime no elige nada ni conoce el arnés. Por eso un evento lleva como datos el fallo y lo que se estaba haciendo, y nunca sólo una frase: hoy siete mensajes incluyen la clase o el texto de un fallo (`actor/cell.rs:713-723`, `:964-968`, `:1132-1190`, `:1353`, `:1433`).
- Evidencia: desde valores sin nombres de la JVM, un modelo reescribe los 1538 textos de fallo de 274 grabaciones sin ninguna diferencia, y falla si le faltan el tipo del mensaje, el fallo original o las causas. Es un modelo diagnóstico de lo que se puede representar, no una prueba de la conducta del runtime: la compatibilidad sólo se declara completa después del replay del runtime en Rust.

## Acceso a la vista JVM
- El renderizador vive por completo en el arnés del oráculo (`examples/classic-parity`) y lee sólo valores públicos. No hacen falta la feature `__jvm-compat`, la dev-dependency del crate sobre sí mismo ni el cambio de `Cargo.toml` que autorizaba Q-X-61 (Q-X-64).
- Condición del Owner: el replay del runtime nativo debe probar que los datos públicos bastan. Si a un slice le falta un dato que no debe ser público, la pregunta vuelve al Owner.
- Los tests unitarios que comparan escenarios internos con el oráculo, como los del scheduler, escriben en el test los nombres esperados.
- `Throwable` y `throw` ya no existen (B6). Una firma recibe un `Failure` sólo donde lo permite el criterio 4 de la eliminación, y un error de su propio dominio en el resto. Los nombres Java de los errores de dominio (`java_class`, `java_name`) quedan fuera de este modelo: los migra una iniciativa aparte antes del primer release, sin bloquear M1 (Q-X-66).

## Fronteras fuera de los callbacks de un actor
Estas fronteras llevaban un `Throwable` y no son callbacks de un actor. Cada una tiene ahora su propio error, decidido por Q-SCH-15 a Q-SCH-17, Q-MBX-17, Q-DSP-13, Q-SYS-11 y Q-EVT-13 y construido en B5.
- Scheduler: una tarea interna devuelve `ControlFlow<Failure>`. `Break(causa)` en `close()` libera el resto sin ejecutarlo, no informa nada y termina el cierre con `CloseError::Stopped(causa)`, que hace fallar la terminación con `TerminationError::SchedulerStopped`; el panic de una tarea se informa y se ejecuta la siguiente (Q-SCH-15). `close()` también puede terminar con `CloseError::TimedOut`. No hay lista de clases fatales ni regla para `SchedulerException` (Q-SCH-16, Q-SCH-17). Un fallo del hilo del timer se informa y termina el hilo. `CloseError::Stopped` no tiene productor en producción hasta S-B1: es la única excepción al criterio 10 que nombra Q-SCH-15. Un `Break` de una tarea vencida fuera de `close()` se informa como el fallo de esa tarea, donde Pekko sólo marca la bandera de interrupción; nada lo produce y se resuelve antes de S-B1.
- Dispatcher: el panic de una tarea del pool se contiene y se descarta, como antes de la migración. Q-MBX-17 (a), que no cambia nada, trata de lo que lanza la cola del usuario en un envío o un turno: se contiene y se informa. Un dispatcher con menos de cero habitantes es `RuntimeError::DispatcherCorrupted`, se informa y después hay un panic real.
- `ExecutionContext::execute` devuelve `Result<(), RejectedExecution>` y `actor_of` falla con `ActorError::Rejected` (Q-DSP-13). El panic de una tarea se informa.
- Terminación: `TerminationError` tiene una sola variante, `SchedulerStopped`, que la producción construye sólo después de S-B1 (Q-SYS-12 (b)); un guardián raíz que falla deja `when_terminated` pendiente, como en Pekko; registrar un callback después del final es `AlreadyTerminated` (Q-SYS-11).
- Suscriptores de eventos: la causa de un `ErrorEvent` es un dato, un `Option<Failure>`. Lo que entra en panic en un suscriptor se contiene donde el runtime publica.
- Loggers: la causa es un `&(dyn Error + 'static)` y `notify_log` devuelve `UnsupportedLogLevel` para un nivel inválido (Q-EVT-13).
- `ByteStringBuilder`: un panic ordinario, como un índice o una aserción de Rust.

## Stash
`stash()` devuelve `Result<(), StashError>` con `NoCurrentMessage` y `AlreadyStashed`; con `?` el segundo stash de un mensaje llega al supervisor y por defecto reinicia, como en Pekko (`Stash.scala:181-186`). `unstash_all()` no tiene fallos propios sobre un deque no acotado. Se rechazó un tipo de contexto que sólo exista dentro de `receive`: cambia 320 firmas y prohíbe apartar el mensaje fallido desde `pre_restart`, cosa que Pekko permite. De la decisión anterior Q-MBX-23, la parte (a), el fallo lanzado, queda sustituida por Q-MBX-24. La parte (b) sigue vigente para el texto de `AlreadyStashed`: el formato `Envelope(<mensaje>,<sender>)` de Pekko, las cadenas por su valor, los tipos estándar por su nombre Rust y `<message without text>` para cualquier otro.

## Divergencias autorizadas y grabaciones
- Las grabaciones originales de Pekko son inmutables: ninguna se edita, se borra ni se regenera, sea su caso aplicable o no. Un panic corriente no tiene grabación de la JVM.
- Todo caso aplicable debe reproducirse sin cambios, incluidos aquellos cuya salida grabada nombra una clase de excepción de la JVM (491 salidas, contando las dos del punto siguiente). Una divergencia es una fila de `cases/approved-differences.tsv` con su decisión y la salida Rust esperada; la única que añade este modelo es el envelope nulo del Stash, aprobada por Q-MBX-24.
- Q-X-65 autoriza a salir del replay exactamente a dos casos: `ie-create-restart` e `ie-create-resume`, porque una creación interrumpida no tiene forma nativa. Cada uno recibe una fila en `cases/not-applicable.tsv` junto a su grabación intacta; mientras esa fila no exista, se reproduce como hoy. Los otros 16 casos de interrupción siguen siendo aplicables.
- Ningún otro caso pasa a ser una divergencia o no aplicable sin la autorización del Owner.

## Consecuencias y alternativas rechazadas
- Un fallo ignorado es un lint del compilador, y los errores se tratan con `match` donde Pekko usa `catch`.
- Rechazado: conservar el desenrollado como canal; un canal lateral `ctx.fail(e)`, que pierde `?`. El cambio rompedor directo, rechazado al principio sólo por el límite de 400 líneas, es el que se adopta desde Q-X-69 y Q-X-70.
- Rechazado: métodos `try_*` en el mismo trait. Liberar los nombres definitivos obligaría a tocar 626 métodos dos veces.
- Q-SUP-1, sustituida en parte por Q-X-59 y Q-X-61: mantener `Throwable` y declarar jerarquías de nombres de clase como modelo de una aplicación. Vigente: la clasificación, sus directivas por defecto y la comparación por subtipo.
- Q-SUP-7, sustituida en parte por Q-X-59 y Q-X-61: los constructores y accesores públicos de `Throwable`. Vigente para `Failure`: campos privados, las invariantes de Q-SUP-1, las cadenas de causas y los tests de la API desde fuera del crate.
- Q-DW-5, sustituida en parte por Q-X-59: la carga tipada dentro de `Throwable`, y su papel en la igualdad, porque `Failure` ofrece identidad (`is_same`) y no igualdad por valor. Vigente: los datos, `dead` y el fallo original. Cada una de estas tres rige completa hasta el slice que sustituye su parte, y su respuesta del Owner no se edita.
- Siguen abiertas y limitadas a la vista JVM: Q-SUP-4, Q-SUP-5, Q-SUP-19. Sigue abierta y no limitada a ella: Q-SUP-10, si un fallo conserva el mensaje completo. Siguen abiertas para Typed, con este modelo como precedente: Q-T-CTX-3 y Q-T-SUP-1.
- Sin cambios: Q-X-5, Q-X-8, Q-X-21, Q-SUP-6, Q-CELL-9, Q-CELL-10, Q-DW-4, Q-SYS-2, y Q-SCH-10 salvo su mapeo a `Throwable`, que elimina Q-SCH-16.

## Referencias
[Principios](../architecture/principles.md), [decisiones](../../decisions.md), [política de testing](../../testing-policy.md), [upstream](../../upstream.md).
