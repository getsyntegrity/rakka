# Filas done con reserva: resolución (Owner, 2026-11-30, Q-X-28)

Cuatro filas vuelven a `partial` (AC-UTIL-006.5, AC-PATH-016, AC-REF-001.3, AC-SUP-015); la nota de cada una dice lo que falta.
Tres siguen `done`:

## AC-UTIL-013: la aserción reasignada pertenece sólo a AC-MBX-010

El contrato de la fila es la cola (`StablePriorityQueue.scala:23-87`): FIFO entre elementos de igual prioridad. Se verifica
directamente contra el jar (casos uc-0342..uc-0348) y en `stable_priority_queue.rs`. La única aserción del spec
(`StablePriorityDispatcherSpec.scala:59-105`) arranca actores con `UnboundedStablePriorityMailbox` y es, literalmente, la A1 de
AC-MBX-010 (`classic-dispatch.md`), que declara a AC-UTIL-013 como dependencia. No es necesaria para el contrato de la cola.

## AC-CFG-020: A3 pertenece sólo a AC-CS-006

El contrato de la fila es el rechazo de `run-by-actor-system-terminate=on` con `terminate-actor-system=off`
(`ActorSystem.scala:473-481`): A1 y A2, grabadas (`cs-0232..cs-0246` y casos SET-CS). A3 (con `run-by...=off`, `terminate()` no
dispara CoordinatedShutdown) no trata ese rechazo; el bloque del contrato la marca «pertenece a AC-CS-006» y AC-CS-006.2 la recoge
como su A2.

## AC-CELL-005: regresión controlada de los dos bordes de `unbecome`

Autorizada por el Owner el 2026-11-30. No es TDD (el código se escribió antes que las pruebas) ni certificación de mutantes. Se
alteró `crates/rakka-actor/src/actor/behavior.rs` (`BehaviorStack::pop`) de a un borde, sobre la integración `d95a8f05`:

| Regresión | Prueba (`tests/classic_hot_swap.rs`) | Resultado |
|---|---|---|
| `Some(false) => return Err(NoActorYet)` por `Entry::Receive` | `a_first_constructor_that_unbecomes_fails_the_creation` | FAILED, `classic_hot_swap.rs:77` |
| `Some(true) => Entry::ReplacedReceive` por `Entry::Receive` | `a_restarting_constructor_that_unbecomes_leaves_the_replaced_instances_receive` | FAILED, `classic_hot_swap.rs:77` |

Restaurado el archivo (`git status` limpio): `cargo test -p rakka-actor --test classic_hot_swap`, 12 passed. El texto de la
`NullPointerException` de la JVM no es un requisito (Q-X-28); se conserva el que ya estaba.

## Deuda de certificación de mutantes (Q-X-23)

Los mutantes se registran y no se ejecutan; no cuentan como verificados. El estudio de coste del 2026-11-30 queda fuera del
repositorio (`rakka-evidence-2026-11-27/mutant-certification/`) y está suspendido por el Owner.
