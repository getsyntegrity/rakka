# Política de capas de test (unitario vs. integración)

Fuente única de verdad de la política de testing de rakka, válida para cualquier agente o persona (Claude, OpenCode, Codex o combinaciones). No depende de skills ni de configuraciones de una herramienta concreta. `AGENTS.md` contiene sólo las reglas esenciales y exige leer este documento, junto con `skills/testing/SKILL.md` (procedimiento), antes de crear, modificar, portar, clasificar o revisar pruebas. Si ambos difieren, no se resuelve por interpretación propia: se reporta al Owner.

Esta política no aprueba decisiones funcionales pendientes ni autoriza implementar módulos. Una diferencia semántica con Pekko sigue requiriendo decisión explícita del Owner (`Q:` en `notes`).

## 1. Elegir la capa

La capa la determina **el alcance y qué componentes ejecuta el test**, no la carpeta ni el nombre del archivo. Un archivo en `tests/` puede ser unitario (p. ej. specs portados de funciones puras como `actor_path_spec.rs`), y un módulo `#[cfg(test)]` podría ser integración si arranca el runtime.

Preguntas, en orden; la primera respuesta afirmativa fija la capa:

1. ¿Usa archivos reales, red, variables de entorno de la máquina o un servicio externo? → **Integración.** La variable que un padre define sólo en su proceso hijo para elegir el rol se rige por la excepción de §2.
2. ¿Necesita un ActorSystem o runtime de actores, o conecta dos o más componentes reales (actores, mailbox + dispatcher + celda, supervisión + hijos, timers + destinatario) para validar un proceso completo? → **Integración.** Esto incluye toda interacción entre actores reales, aunque sea en memoria y en el mismo proceso.
3. ¿El spec de Pekko que se porta arranca actores reales? → **Integración.** No se convierte en unitario sustituyendo el runtime por mocks.
4. ¿Valida un comportamiento concreto de una función, componente o transición de estado, aunque el componente sea el real (p. ej. un mailbox aislado, la decisión de una estrategia de supervisión, una transición de estado), con a lo sumo dobles pequeños para aislar un colaborador? → **Unitario.**

Usar un componente real no vuelve integración a un test: probar una implementación real de forma aislada sigue siendo unitario. La integración aparece al conectar componentes y validar el proceso del escenario.

Si una aserción del contrato exige ambos niveles (la lógica interna y el comportamiento observable en el sistema), se escriben las dos pruebas; una no sustituye a la otra.

## 2. Tests unitarios

Livianos, rápidos, aislados y atómicos: un comportamiento por caso (puede tener varias aserciones).

- Sin ActorSystem, runtime de actores, servicios externos ni contenedores.
- Sin red, archivos reales, variables de entorno de la máquina ni servicios instalados.
- Sin `sleep` para esperar resultados.
- Tiempo y azar bajo control (reloj y fuente aleatoria inyectables) cuando afecten al comportamiento.
- Mocks, stubs o fakes sólo para aislar un colaborador. Una función pura se prueba directamente, y un componente real probado de forma aislada puede tener tests unitarios: no es obligatorio mockear el componente bajo prueba. No hace falta una librería de mocks ni nuevas dependencias de testing si un doble pequeño alcanza.
- El resultado esperado sale del contrato (Pekko, golden, valores escritos a mano), nunca de reimplementar el algoritmo de producción en el test.
- Ubicación: junto al componente, con las convenciones de Rust (`#[cfg(test)] mod tests` en el mismo archivo) y las del repositorio.
- TDD estricto: RED real (falla por la razón correcta, con comando y salida guardados) antes del código de producción, luego GREEN y refactor.

**Excepción: procesos hijo en tests unitarios.** Un unitario puede ejecutar su escenario en un proceso hijo del mismo binario de tests sólo en uno de estos casos:

1. desbordamiento de pila;
2. doble panic;
3. un fallo al destruir thread-locals que `catch_unwind` no puede observar;
4. un fallo concreto y declarado que puede impedir que el escenario termine y que un test ordinario dentro del mismo proceso no puede acotar y observar de forma segura;
5. las regresiones de la función auxiliar que ejecuta esos hijos.

En lo que sigue, un *hijo de escenario* es un proceso que un unitario inicia, directamente o mediante una función auxiliar, para ejecutar su escenario; un *proceso de regresión* es el que inician las regresiones de la función auxiliar para probarla. Un proceso que esas regresiones lanzan directamente, sin la ejecución de la función auxiliar, es sólo un proceso de regresión; el que inician mediante la ejecución de la función auxiliar es ambas cosas y cumple las reglas del hijo de escenario. Donde este texto dice que la función auxiliar actúa sobre un hijo de escenario, un test que lo inicia directamente lo hace él mismo.

Se cumplen todas estas condiciones:

- **Motivo declarado.** El test o su función auxiliar dice qué aísla.
- **Selección determinista.** El padre pasa el nombre exacto del test. Las variables de entorno sólo eligen el rol del proceso, se definen sólo en el hijo y no transportan datos ni resultados esperados. Un hijo de escenario que no encuentra el test hace fallar al padre.
- **Finalización explícita.** El hijo de un escenario sale con un código propio, distinto de 0 y de los de libtest, sólo si su escenario llegó al final. El padre exige ese código exacto. Las regresiones de la función auxiliar pueden exigir en su lugar el éxito de libtest con exactamente un test aprobado, o terminar el hijo.
- **Límite de ejecución.** El hijo de un escenario tiene un único límite explícito y absoluto, contado desde un spawn exitoso. Cubre el cierre de la salida estándar del hijo, el cierre de su salida de error cuando se captura, y su salida del proceso; esperar uno no reinicia el tiempo de otro. La creación del proceso y las demoras del planificador quedan fuera del tiempo medido. Un proceso de regresión lanzado directamente, sin la ejecución de la función auxiliar, se rige por sus límites explícitos de observación y de limpieza.
- **Plazo de limpieza.** Un período separado, explícito y acotado cubre terminar, recoger y, en el camino normal, vaciar la salida restante. Un hijo que no se recoge en ese plazo se informa y hace fallar el test. La limpieza defensiva en el drop nunca hace panic y puede tomar un segundo período igual después de una limpieza fallida, por lo que el presupuesto de espera declarado de una ejecución de la función auxiliar es como máximo el límite de ejecución más dos plazos de limpieza, sujeto al sistema operativo y al planificador. No se garantiza terminar ni recoger un proceso cuando el sistema operativo no puede completarlo.
- **El timeout es un fallo.** Agotar un límite hace fallar el test, nunca es motivo para reintentar, y sólo es un resultado esperado en las regresiones de la propia función auxiliar.
- **Timeout legible por máquina.** La función auxiliar, cuando una ejecución agota su límite de ejecución, y su observador, cuando agota el suyo, imprimen la línea exacta `RAKKA_TEST_INFRA_CHILD_TIMEOUT` por la salida capturada del test, una vez por cada ejecución así. El hijo del escenario nunca la imprime. El motor de mutación clasifica esa línea como TIMEOUT, nunca como mutante muerto.
- **Huérfanos.** El padre termina y recoge sólo cuando retorna o hace unwinding. Un padre que termina abruptamente (SIGKILL, abort, desbordamiento de pila, `process::exit`) no hace ninguna de las dos cosas. El hijo de escenario entonces termina por sí mismo cuando se cierra su entrada estándar, de forma cooperativa: requiere que el hijo no esté detenido, que su hilo vigilante se ejecute y que ningún otro proceso retenga el extremo de escritura del pipe. Un proceso de regresión lanzado directamente no tiene ese vínculo: si su padre termina abruptamente, depende de su propia ejecución acotada.
- **Sin descendientes.** Un escenario no inicia procesos. Sólo las regresiones de la función auxiliar pueden añadir un nivel de procesos. Su padre inmediato puede terminar y recoger ese descendiente; el proceso de test no hace ninguna de las dos cosas. En otro caso, sólo termina por el cierre del pipe de su padre o por su propio escenario acotado.

No autoriza otros ejecutables, otros usos del entorno, `sleep` como sincronización (un `sleep` corto de sondeo sólo para supervisar la vida de un proceso), esperas sin un límite declarado más allá de lo que el sistema operativo tarde en crear, planificar o terminar un proceso, ni tests no deterministas. En las regresiones de la función auxiliar, un sleep acotado también puede producir el cuelgue que se prueba o situarlo respecto de un límite. Lo demás de la sección sigue vigente.

**Fallo de limpieza ambiguo.** Las esperas de limpieza directas de las regresiones de la función auxiliar no imprimen el marcador de timeout, así que el motor de mutación puede informar KILLED cuando una falla. Un defecto funcional demostrado al terminar o recoger procesos, un timeout de infraestructura y un fallo de limpieza ambiguo son tres cosas distintas. Un KILLED crudo cuyo log contiene `cleanup failed:` no es evidencia suficiente de detección, y que el mutante cambie el código que termina o recoge procesos es contexto necesario, no prueba suficiente. La detección se acepta sólo si la evidencia muestra el fallo funcional buscado y lo distingue del agotamiento de un límite de infraestructura; en otro caso, la evaluación de certificación la registra como UNRESOLVED. UNRESOLVED es un resultado de esa evaluación, no del motor de mutación: se conserva el resultado crudo del motor y la detección no cuenta para una certificación de mutación exitosa.

**Excepción transitoria (cerrada).** Estos once unitarios del paquete `rakka-actor`, anteriores a esta excepción, conservan su forma actual hasta que una tarea aparte los migre. Dos están en `examples/classic-parity/structures_cases.rs` y se ejecutan en el target de test `recorded_pekko`; los cuatro de `classic_failure_chains` están en `tests/`:

- `actor::failure::failure_tests::a_very_long_chain_of_initialization_causes_is_dropped`
- `actor::failure::failure_tests::a_very_long_chain_of_original_failures_is_dropped`
- `actor::failure::failure_tests::a_very_long_chain_of_causes_is_shown_and_walked_without_a_frame_per_link`
- `actor::scheduler_tests::a_timed_out_close_releases_tasks_whose_destructors_panic_and_the_process_survives`
- `actor::scheduler_tests::only_a_non_fatal_failure_on_close_is_a_tracing_error_with_its_cause`
- `recorded_pekko`: `structures_cases::tests::the_expected_panic_of_a_switch_action_does_not_run_the_panic_hook`
- `recorded_pekko`: `structures_cases::tests::cases_evaluated_in_parallel_leave_the_panic_hook_in_place`
- `classic_failure_chains::a_very_long_chain_through_user_errors_is_dropped`
- `classic_failure_chains::a_very_long_chain_through_user_errors_is_shown_and_walked`
- `classic_failure_chains::a_user_drop_that_panics_in_the_middle_of_a_chain_leaves_every_other_link_released`
- `classic_failure_chains::two_threads_dropping_the_last_two_clones_of_a_chain_release_it_once`

Se aplica sólo a esos once tests. No autoriza a otro test a usar sus mecanismos, no se extiende a más tests y no agrega un sexto caso permanente a la lista de arriba. Los tests nuevos cumplen esta excepción tal como está escrita arriba.

## 3. Tests de integración

Validan el proceso completo de un escenario contractual con los componentes reales involucrados.

- Usan el runtime, mailbox, dispatcher, supervisión, timers y demás componentes reales que el escenario requiera.
- No se mockean los componentes cuya integración se valida. Pueden sustituirse colaboradores ajenos al escenario, pero **la frontera sustituida se declara explícitamente** (comentario en el test y nota en la evidencia).
- Verifican resultados observables: mensajes, orden contractual, fallos, reinicios, terminación, cancelación de timers y efectos.
- Sincronización explícita (probes, latches, canales, futuros) y esperas acotadas con timeout. Sin sleeps arbitrarios, sin puertos fijos, sin depender del orden de ejecución entre tests.
- Liberan actores, sistemas, archivos temporales y demás recursos incluso ante fallos (guardas `Drop`/RAII, no limpieza al final del cuerpo del test).
- Recursos externos: entornos aislados; Testcontainers cuando haga falta un servicio externo. No es requisito para integración local entre actores.
- Ubicación: en el directorio `tests/` del crate. Si cruzan Classic y Typed o varios crates, ver §4.

## 4. Organización

| Alcance | Dónde |
|---|---|
| Unitario | Junto al componente (`#[cfg(test)]` en el módulo) según las convenciones de Rust y del repositorio |
| Integración de un crate | `crates/<crate>/tests/` |
| Integración transversal Classic/Typed o de varios crates | Crate interno **`rakka-testint`** (ubicación **prevista**, aún no existe) |

`rakka-testint` es un crate interno del workspace, dedicado a pruebas, **no publicable** (`publish = false`). No es el testkit público que usarán los usuarios de Rakka para probar sus propios actores (`AC-TK-*`); son cosas distintas y no deben confundirse ni compartir API.

Mientras `rakka-testint` no exista, no se crea ni se modifica `Cargo.toml` por iniciativa de un agente: crear el crate es una tarea explícita aparte. Hasta entonces, una integración transversal necesaria se deja identificada como dependencia pendiente (ver §6).

## 5. Ejemplos

| Caso | Capa | Por qué |
|---|---|---|
| Cálculo de backoff (`min`, `max`, `randomFactor`, nº de reinicio → retardo) | Unitario | Función pura; el azar se inyecta o se fija con factor 0. Se verifica el valor esperado escrito a mano desde el contrato, sin recalcular con la fórmula de producción. |
| Un hijo falla y se reinicia por completo (preRestart, nueva instancia, postRestart, mensajes posteriores) | Integración | Requiere supervisión, celda, mailbox y dispatcher reales; se observa el ciclo de vida completo. |
| Orden de mensajes entre dos actores reales | Integración | Interacción entre actores reales sobre mailbox y dispatcher reales; con un doble no se demuestra. El orden FIFO de un mailbox probado de forma aislada, sin actores, es unitario. |
| Parser (HOCON, path, address) sobre una cadena en memoria | Unitario | Sin I/O; entrada y salida son valores. |
| Carga de configuración real desde archivos temporales | Integración | Usa el sistema de archivos real; el directorio temporal es único por test y se elimina aunque el test falle. |
| Transición de estado de un componente (p. ej. estado de un `Terminated`/watch aislado) | Unitario | Un comportamiento, sin runtime. |
| Cancelación de un timer programado y no entrega posterior del mensaje al actor destinatario | Integración | Conecta scheduler real y actor receptor; con tiempo controlable si el scheduler lo admite, sin sleeps arbitrarios. Cancelar una tarea en el scheduler aislado, con reloj controlado y sin destinatario real, es unitario. |

No se exige una integración artificial a funciones puras que no tienen una frontera de integración relevante.

## 6. Secuencia por unidad y cierre de filas

Por cada unidad:

1. Al extraer el contrato, marcar cada aserción como **unitaria** o **de integración** (con la capa justificada según §1).
2. Desarrollar con TDD unitario.
3. Agregar y ejecutar la integración correspondiente **en cuanto los componentes reales estén disponibles**, y en todo caso antes de cerrar la unidad. No acumular toda la integración para el final del proyecto.
4. Verificar la trazabilidad **contrato → escenario → prueba → evidencia** (la fila del inventario, la aserción, el test que la cubre y el comando/salida que lo prueba).
5. Actualizar `impl`/`validation` sólo cuando se cumplan las reglas vigentes de `AGENTS.md`.

Costuras temporales: un doble que cumpla las aserciones del contrato (ver `docs/implementation-order.md`) permite avanzar con unitarios antes de que exista el componente real, pero **un doble no acredita la integración con el componente sustituido**. Mientras falte esa integración necesaria, la fila permanece `partial` y se identifica el componente real y la prueba pendiente.

Reglas que se mantienen sin cambios:

- Cobertura de producción ≥95 % por crate, sin exclusiones (`AGENTS.md`, Q-X-14), con `cargo llvm-cov` (la cobertura combinada de ambas capas cuenta; no hay un porcentaje obligatorio separado por capa; se documentan comando, resultado y líneas sin cubrir). La cobertura de integración no sustituye los unitarios necesarios, ni demuestra paridad, ni permite omitir escenarios contractuales.
- Una pregunta abierta (`Q:`) impide cerrar el comportamiento afectado: `partial`, no `done`, aunque ambas capas estén verdes.

## 7. Paridad con Pekko

- Al clasificar y portar un spec, se conservan sus aserciones observables.
- Los tests diferenciales contra los jars oficiales (`tools/oracle/`, `*.golden`) son validación de paridad y complementan tanto unitarios como integración; **no** eximen de escribir las aserciones necesarias en cada capa.
- Tests verdes y cobertura alta no demuestran paridad por sí solos.
- Una diferencia semántica con Pekko requiere decisión explícita del Owner.

## 8. Lista de verificación rápida

- [ ] Cada aserción del contrato tiene capa asignada y justificada por alcance, no por carpeta.
- [ ] Los unitarios no arrancan sistema, no tocan I/O/entorno, no duermen y no recalculan el resultado con el algoritmo de producción (salvo la excepción de procesos hijo de §2).
- [ ] Las integraciones usan componentes reales, declaran la frontera sustituida, esperan con límite y liberan recursos ante fallos.
- [ ] Los specs de Pekko con actores reales están clasificados como integración.
- [ ] Hay RED real guardado antes del código y GREEN después.
- [ ] La trazabilidad contrato → escenario → prueba → evidencia está completa, o la fila queda `partial` con la dependencia pendiente anotada.
- [ ] Cobertura de producción ≥ 95 % por crate documentada (comando, resultado y líneas sin cubrir).
