# ADR-0002 — Modelo nativo de fallos y supervisión
Estado: aceptado por el Owner el 2026-12-18 (Q-X-58 a Q-X-62, Q-MBX-24). Es la parte de fallos de STR-003 (adaptación JVM/Rust) dentro de M0.1 y ninguna implementación empieza sin una autorización aparte. Fuente inspeccionada en `6c73965c924c7ccad78cafaa07d07d7a951739e4`; las rutas Rust son relativas a `crates/rakka-actor/src` y las de Pekko a `upstream/pekko/actor/src/main/scala/org/apache/pekko/actor` (v2.0.0).

## Contexto
Pekko First (Q-X-11) fija el contrato observable, no el mecanismo de la JVM. Hoy un actor falla desenrollando la pila con un `Throwable` (`actor/fault.rs:620`), los hooks no devuelven nada y `receive` devuelve `bool` (`actor/props.rs:54-142`), y los deciders comparan nombres de clase de la JVM (`actor/supervision.rs:33-60`). En producción hay 13 llamadas a `throw`, 35 `catch_unwind` y 5 `resume_unwind`. No hay ningún release publicado.

## Decisión
| Tema | Decisión | Id |
|---|---|---|
| Canal | Un fallo recuperable es un valor devuelto en `receive`, behaviors, `unhandled`, hooks de ciclo de vida, `SupervisorHooks` y fábricas falibles. `Handled` sustituye a `bool`. Un panic se aísla en la frontera de la celda y nunca es un canal | Q-X-58 |
| Valor | `Failure` con un `FailureKind` no exhaustivo; los errores del usuario entran con `?` | Q-X-59 |
| Panic | La directiva por defecto de `FailureKind::Panic` es Restart | Q-X-60 |
| Vista JVM | `Throwable` pasa a ser privado del crate; una feature privada lo muestra al arnés del oráculo | Q-X-61 |
| Transición | El trait antiguo convive con el nativo tras un único puente, y se elimina antes del primer slice de supervisión de Typed, del cierre de M1 o de cualquier release, lo que ocurra primero | Q-X-62 |
| Stash | `StashError`, sin envelope nulo | Q-MBX-24 |

```rust
pub struct Failure(Arc<Inner>); // Clone, Send, Sync; does not implement Error
#[non_exhaustive]
pub enum FailureKind {
    Recoverable, Severe, Killed,
    Panic { message: Option<String> },
    DeathPact { dead: ActorRef },
    Initialization { actor: ActorRef, phase: InitializationPhase, cause: Failure },
}
#[non_exhaustive]
pub enum InitializationPhase { Creation, PreRestart { original: Failure }, PostRestart { original: Failure } }
impl<E: Error + Send + Sync + 'static> From<E> for Failure { /* Recoverable */ }
// Failure: kind(), downcast_ref::<E>(), as_error(), is_same(), severe(e), from_boxed(e)

#[must_use] pub enum Handled { Yes, No }
fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure>;
fn pre_restart(&mut self, ctx: &mut ActorContext, reason: &Failure, msg: Option<&AnyMessage>) -> Result<(), Failure>;
// pre_start, post_stop, post_restart and unhandled also return Result<(), Failure>
pub fn try_new<A: Actor>(f: impl Fn(&mut ActorContext) -> Result<A, Failure> + Send + Sync + 'static) -> Props;
pub type Decider = Arc<dyn Fn(&Failure) -> Directive + Send + Sync>; // SupervisorHooks::decide returns Result
```

## Representación
Un prototipo de sólo compilación fuera del repositorio (`rakka-pending-2026-12-18/str-003-native-failure/prototype`, rustc 1.100.0) aceptó la forma propuesta y rechazó diez controles negativos. No se ejecutó: no hay tiempos ni evidencia en ejecución.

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
| `Initialization`, toda fase | `ActorInitializationException` y sus dos subtipos | Stop | actor, causa, fallo original |
| `Killed` | `ActorKilledException` | Stop | — |
| `DeathPact` | `DeathPactException` | Stop | actor muerto |
| `Recoverable` | cualquier otra `Exception` | Restart | error del usuario |
| `Severe` | un `Throwable` que no es `Exception` | Escalate | error del usuario |
| `Panic` | sin equivalente; se trata como una `RuntimeException` | Restart | mensaje |

Los deciders propios comparan `kind()` o `downcast_ref`, y comparar `Initialization { .. }` cubre sus subtipos, como en Pekko. Los deciders siguen siendo totales: la directiva que Pekko aplica donde un decider no está definido (`FaultHandling.scala:371`) la escribe el autor. Un decider que puede fallar se escribe como `SupervisorHooks::decide`; su fallo es del supervisor, como hoy. Los helpers por lista de clases de AC-SUP-012 no tienen forma nativa; esa fila decide su adaptación en su propio slice.

Un panic reinicia al hijo, como hoy (`tests/classic_throwable_classification.rs:133`), y lo detiene con la estrategia de parada, también como hoy. Los defectos que informa un panic de Rust (índice, aritmética, valor ausente) son `RuntimeException` en Pekko y reinician. Se consideró y se rechazó Escalate: un `unwrap` en un actor de nivel superior haría fallar a `/user` y terminaría todo el sistema, como muestra la línea 156 de ese archivo para un `Error`, contra el aislamiento que motivó Q-X-5. Una estrategia que quiera escalar compara `kind()`.

## Qué hace NonFatal
- En Pekko es conducta, no texto: decide si un fallo se supervisa (`dungeon/FaultHandling.scala:353-359`). Lo que rechaza sale del actor y llega al handler de errores no capturados, que lo registra, termina la JVM o termina el sistema (`ActorSystem.scala:875-900`).
- `InterruptedException` es una tercera ruta: se supervisa, pero envuelta, y durante la creación marca al actor como fallado fatalmente (`ActorCell.scala:678`).
- Es independiente del decider: `AssertionError` es no fatal y escala; `InterruptedException` es fatal y es una `Exception`. `NoStackTrace` es otra cosa, y afecta al texto y a los deciders que preguntan por ella (Q-CELL-11).
- En rakka, `is_fatal` no tiene ningún consumidor en el runtime, pero la interrupción se trata en `actor/cell.rs:956` y `:1133` y en `actor/termination.rs:126`, y el scheduler deja de cerrar según su propia lista de fatales (`actor/scheduler.rs:541`, `:595`). Esas ramas se quedan, y sólo las alcanza un `Throwable`.
- No hay un kind nativo para esto: un abort, un desbordamiento de pila o la memoria agotada terminan el proceso y no se pueden supervisar (Q-SUP-6). Por eso `Severe` no se llama fatal.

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
- JVM: el mismo evento se presenta con los nombres de clase y los textos de Pekko, sólo cuando el arnés lo elige mediante la vista privada. La elección cambia texto, nunca una decisión.
- Ambos parten de un único renderizador con dos tablas de nombres, así que ningún mensaje se escribe dos veces.

## Acceso a la vista JVM
- El módulo se compila siempre y es privado. La feature `__jvm-compat` sólo lo reexporta, oculto en la documentación: exactamente un `cfg` sobre ella, de modo que tests y aplicaciones ejecutan el mismo kernel y la feature no cambia ninguna conducta.
- `rakka-actor` depende de sí mismo como dev-dependency con esa feature. Los tests de integración y el ejemplo de paridad ven la vista con los comandos de hoy; una aplicación no (E0432). Esto cambia `Cargo.toml`, que Q-X-61 autoriza sólo para este fin.

## Stash
`stash()` devuelve `Result<(), StashError>` con `NoCurrentMessage` y `AlreadyStashed`; con `?` el segundo stash de un mensaje llega al supervisor y por defecto reinicia, como en Pekko (`Stash.scala:181-186`). `unstash_all()` no tiene fallos propios sobre un deque no acotado. Se rechazó un tipo de contexto que sólo exista dentro de `receive`: cambia 320 firmas y prohíbe apartar el mensaje fallido desde `pre_restart`, cosa que Pekko permite.

## Divergencias autorizadas y grabaciones
Las grabaciones nunca se editan: 491 salidas grabadas nombran una clase de excepción de la JVM y deben reproducirse sin cambios. Una divergencia es una fila de `cases/approved-differences.tsv` con su decisión y la salida Rust esperada, junto a la grabación intacta. La única nueva es el envelope nulo del Stash, aprobada por Q-MBX-24. Un panic corriente no tiene grabación de la JVM.

## Consecuencias y alternativas rechazadas
- Un fallo ignorado es un lint del compilador, y los errores se tratan con `match` donde Pekko usa `catch`.
- Rechazado: conservar el desenrollado como canal; un canal lateral `ctx.fail(e)`, que pierde `?`; un cambio rompedor directo, que no cabe en el límite de 400 líneas.
- Rechazado: métodos `try_*` en el mismo trait. Liberar los nombres definitivos obligaría a tocar 626 métodos dos veces.
- Sustituidas en parte: Q-SUP-7 (forma pública), Q-SUP-1 y Q-DW-5 (mecanismo, no clasificación). Siguen abiertas y limitadas a la vista JVM: Q-SUP-4, Q-SUP-5, Q-SUP-19. Siguen abiertas para Typed, con este modelo como precedente: Q-T-CTX-3 y Q-T-SUP-1.
- Sin cambios: Q-X-5, Q-X-8, Q-X-21, Q-SUP-6, Q-CELL-9, Q-CELL-10, Q-SCH-10, Q-DW-4, Q-SYS-2.

## Referencias
[Principios](../architecture/principles.md), [decisiones](../../decisions.md), [política de testing](../../testing-policy.md), [upstream](../../upstream.md).
