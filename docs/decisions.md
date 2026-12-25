# Registro único de decisiones del Owner

Generado desde `docs/inventory/contracts/*.decisions.tsv` y las decisiones transversales por `tools/` (ver `docs/inventory/README.md`). Fuente de la tabla machine-readable: `docs/decisions/register.tsv`.

**Estado: 441 decisiones: 0 bloqueantes, 209 propuestas, 163 aceptadas, 65 aceptadas con cambios, 4 rechazadas.** Las respuestas del Owner (con fecha y autor) figuran en la sección 6 y se leen de `docs/decisions/owner-decisions.tsv`; una respuesta no cierra por sí sola las filas afectadas: eso exige implementación y validación.

## 1. Ya autorizado (instrucciones explícitas del Owner)

| ID | Autorización | Alcance |
|---|---|---|
| A-1 | Apache Pekko 2.0.0 es la fuente de verdad, fijada en `upstream/pekko` @ `9fbd2283b1cf701c90a1223bf621942c191db61f` (= `v2.0.0^{}`, verificado con `git ls-remote` el 2026-11-18). Sustituye a la referencia 1.7.1 (decisión Q-X-11). | todo |
| A-2 | `feat/pekko-rust-pilot-migration` es la rama de integración; `main` y `develop` están discontinuadas (referencia histórica hasta que el Owner decida archivarlas); sin push directo a la rama de integración salvo pedido explícito del Owner, sin force push ni borrado de ramas sin autorización; las ramas salen de `origin/feat/pekko-rust-pilot-migration`. | proceso |
| A-3 | TDD estricto RED → GREEN → REFACTOR con evidencia real; gates de la decisión Q-X-14 (cobertura de producción ≥95 % por crate, que sustituye al 90 % de líneas nuevas anterior); nombres que expresan propósito. | todas las unidades |
| A-4 | Ninguna diferencia semántica se acepta sin decisión explícita del Owner; una pregunta abierta impide cerrar el comportamiento afectado. | todas las filas con `Q-` |
| A-5 | Ningún comportamiento se elimina por ser difícil de expresar en Rust; las exclusiones requieren autorización explícita. | todo el inventario |
| A-6 | Classic y Typed completos, con interoperabilidad y testkits necesarios, están en alcance. | inventario |

## 2. Cómo responder

Responder con una de estas formas por decisión (o por bloque): `aceptar` (se adopta la recomendación tal cual), `aceptar con cambios: <texto>`, `rechazar: <alternativa>`. Una respuesta global válida es `aceptar todas las recomendaciones excepto: <lista>`. Cada respuesta se registra en una fila de `docs/decisions/owner-decisions.tsv` (`id`, `status` = `accepted` | `accepted_with_changes` | `rejected`, `decided_on` AAAA-MM-DD, `decided_by`, `decision`); es la única fuente editable y este documento, `register.tsv` y los conteos se regeneran desde ella sin perder respuestas. Hasta entonces no hay aprobación.

## 3. Bloqueos reales

Impiden cerrar el comportamiento afectado aunque el resto de la unidad avance.

## 4. Decisiones transversales (afectan a varias unidades)

Decidirlas primero: desbloquean la mayor parte de las propuestas por unidad.

### Q-X-1 — Implementación de HOCON (parser y carga)

- **Estado:** aceptada con cambios
- **Evidencia:** Plan docs/superpowers/plans/2026-10-30-ac-cfg-parser-loading.md: golden de 161 casos contra Typesafe Config 1.4.9; `hocon-parser` 1.14.2 diverge en `+=` entre capas, duraciones negativas, `"ON"` e `include classpath()`; `hocon-rs` 0.2.0 no tiene `withFallback`; `hocon` 0.9.0 sin mantenimiento desde 2022.
- **Alternativas:** (A) subconjunto propio sin dependencias; (B) `hocon-parser` tras fachada con una `Q:` por divergencia; (C) (B) más parche upstream.
- **Recomendación:** (A), con el golden como suite de aceptación y ampliado antes de implementar. Alias: Q-CFG-1.
- **Filas afectadas:** AC-CFG-001; AC-CFG-017.*; todo lo que lee Config
- **Unidades afectadas:** AC-CFG, AC-SER (WireConfig), todas las que leen reference.conf
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A) (parser HOCON propio). Condición: antes de implementar P07, ampliar el golden con las claves del reference.conf de 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-2 — Registro nombre → fábrica en lugar de reflexión por FQCN

- **Estado:** aceptada con cambios
- **Evidencia:** AC-CFG-016, AC-EXT-003, DynamicAccessSpec.scala:40,50,59,72; el inventario ya propone el registro; `inventory`/`linkme` descartado como mecanismo principal (dependen del linker).
- **Alternativas:** (A) `FactoryRegistry<Producto>` por punto de extensión; (B) un registro único con `Any`; (C) macros de registro global.
- **Recomendación:** (A); un nombre no registrado devuelve un error de configuración que lleva el nombre. Abierto dentro de la decisión: tipo del error (`ConfigurationException` o propio). Alias: Q-CFG-2.
- **Filas afectadas:** AC-CFG-016; AC-EXT-003; AC-MBX-004; AC-DSP-010; AC-EVT-011; AC-SCH-010; AC-SER-*
- **Unidades afectadas:** AC-CFG, AC-EXT, AC-MBX, AC-DSP, AC-EVT, AC-SCH, AC-SER
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A). El error de nombre no registrado es ConfigurationException del crate, como en Pekko. (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-3 — Tipo de los mensajes en Classic

- **Estado:** aceptada
- **Evidencia:** actor-classic.md pregunta 2; Classic es dinámico (`Any` + `PartialFunction`); `unhandled`, `become` y `UnhandledMessage` dependen de poder rechazar un mensaje.
- **Alternativas:** (A) `Box<dyn Any + Send>` y `receive` que hace downcast y devuelve Handled/Unhandled; (B) enum por actor.
- **Recomendación:** (A); el tipado fuerte queda en `rakka-actor-typed`.
- **Filas afectadas:** AC-REF-002; AC-CELL-001; AC-ASK-001
- **Unidades afectadas:** AC-REF, AC-CELL, AC-ASK, AC-FSM, AC-RT
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A). (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-4 — Runtime y modelo de ejecución

- **Estado:** aceptada con cambios
- **Evidencia:** actor-classic.md pregunta 3; `BoundedMailbox` bloquea al emisor (no encaja en async); claves de `fork-join-executor`; rueda de timers `LightArrayRevolverScheduler`.
- **Alternativas:** (A) pools de hilos propios con interfaz de ejecutor y futuros agnósticos del runtime; (B) atar el port a tokio.
- **Recomendación:** (A): preserva el bloqueo del emisor, `PinnedDispatcher` y las claves de configuración; tokio puede ser un adaptador opcional más adelante.
- **Filas afectadas:** AC-DSP-008; AC-MBX-007; AC-SCH-008
- **Unidades afectadas:** AC-DSP, AC-MBX, AC-SCH, AC-CELL, AC-ASK
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A). virtualize y virtual-thread-start-number se aceptan y se ignoran con un warning. minimum-runnable sigue el default de 2.0.0 (-1). (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-5 — Qué es un fallo supervisable

- **Estado:** aceptada con cambios
- **Evidencia:** actor-classic.md pregunta 1; Pekko distingue Exception (reinicia) de Error/Throwable (escala).
- **Alternativas:** (A) `Err` y `panic` son fallos supervisables, tratados como Exception; (B) `panic` escala; (C) no capturar panics.
- **Recomendación:** (A): capturar panics preserva el aislamiento entre actores; (C) lo rompe.
- **Filas afectadas:** AC-SUP-001; AC-SUP-004; AC-SYS-015; AT-SUP-002
- **Unidades afectadas:** AC-SUP, AC-CELL, AT-SUP
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A). Documentar que con panic=abort no hay supervisión de panics. (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-6 — Suscripción por jerarquía de tipos en EventStream

- **Estado:** aceptada
- **Evidencia:** actor-classic.md pregunta 5; Rust no tiene herencia; AC-UTIL-008, AC-EVT-003.
- **Alternativas:** (A) `TypeId` exacto más canales padre declarados por el tipo de evento; (B) enum cerrado de eventos.
- **Recomendación:** (A).
- **Filas afectadas:** AC-UTIL-008; AC-EVT-003
- **Unidades afectadas:** AC-EVT, AC-UTIL, AT-EVT
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A). (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-7 — Loggers como actores o backend directo

- **Estado:** aceptada
- **Evidencia:** actor-classic.md pregunta 8; `LoggerSpec` y `EventFilter` dependen del handshake InitializeLogger/LoggerInitialized (AC-EVT-011).
- **Alternativas:** (A) loggers como actores con el handshake; (B) backend directo a `tracing`.
- **Recomendación:** (A): permite portar `LoggerSpec` y `EventFilter` sin cambios; `tracing` puede ser un logger más.
- **Filas afectadas:** AC-EVT-011; AC-TK-*
- **Unidades afectadas:** AC-EVT, AC-TK, AT-LOG
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (A). (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-8 — Typed sobre Classic o runtime tipado nativo

- **Estado:** aceptada
- **Evidencia:** docs/implementation-order.md (sección Decisión previa); `ActorAdapter`, `ActorContextAdapter`, `ActorSystemAdapter` en actor-typed/.../internal/adapter/.
- **Alternativas:** (a) replicar las capas de Pekko; (b) runtime tipado nativo con interop aparte.
- **Recomendación:** (a): cada contrato heredado se implementa y valida una sola vez y la interop sale casi gratis.
- **Filas afectadas:** AT-SYS-011; AT-ADP-*; todas las AT-*
- **Unidades afectadas:** todas las AT-*
- **Origen:** transversal
- **Respuesta del Owner:** aceptar (a): Typed sobre Classic. (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-9 — Agrupación de presentación: Done, Timeout, null y unidades de duración (Q-UTIL-1..5)

- **Estado:** agrupación de presentación (se responde por miembro, nunca en bloque)
- **Miembros (decisiones independientes):** Q-UTIL-1, Q-UTIL-2, Q-UTIL-3, Q-UTIL-4, Q-UTIL-5
- **Evidencia:** docs/superpowers/plans/2026-10-30-ac-util-core.md, sección Preguntas abiertas. Es sólo un encabezado: no tiene estado ni respuesta propios.
- **Alternativas:** No aplica: cada miembro tiene sus propias alternativas.
- **Recomendación:** Sin recomendación propia. Responder cada miembro por separado (Q-UTIL-1, Q-UTIL-2, Q-UTIL-3, Q-UTIL-4, Q-UTIL-5); una respuesta a Q-X-9 se rechaza y ninguna respuesta de un miembro aprueba ni rechaza a los demás.
- **Filas afectadas:** (las filas de cada miembro)
- **Unidades afectadas:** AC-UTIL
- **Origen:** transversal

### Q-X-10 — Límites del módulo: remote, cluster, streams, persistence, http

- **Estado:** aceptada
- **Evidencia:** actor-classic.md sección Límites del módulo; ninguno vive en `pekko-actor`/`pekko-actor-typed`; hay ganchos (AC-SYS-018, AC-DW-010/012, AC-SER-007).
- **Alternativas:** (A) fuera del alcance; el trait `ActorRefProvider` se deja abierto; (B) incluir alguno.
- **Recomendación:** (A). Es el límite con que se armó el inventario; no fue autorizado explícitamente.
- **Filas afectadas:** AC-SYS-018; AC-CFG-008
- **Unidades afectadas:** AC-SYS, AC-CFG, AC-DW, AC-SER
- **Origen:** transversal
- **Respuesta del Owner:** autoriza el alcance (A): sólo actor y actor-typed locales (sin remoting, cluster, persistence, streams ni HTTP). (Owner (respuesta al lote 01), 2026-11-18)

### Q-X-11 — Versión de referencia: Apache Pekko 2.0.0

- **Estado:** aceptada
- **Evidencia:** upstream/pekko @ v2.0.0 (commit 9fbd2283b1cf701c90a1223bf621942c191db61f); docs/upstream.md. Sustituye a A-1 (1.7.1).
- **Alternativas:** (a) 2.0.0; (b) mantener 1.7.1.
- **Recomendación:** (a).
- **Filas afectadas:** todas las filas
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: la referencia es Apache Pekko 2.0.0 (upstream/pekko @ v2.0.0). Sustituye a A-1 (1.7.1). (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-12 — Oráculo oficial: CLI Java del piloto con rust-anything

- **Estado:** aceptada
- **Evidencia:** oracle/ (Java 17), `rust-anything app record/replay`. El oráculo jshell + goldens de tools/oracle queda deprecado y sus escenarios se convierten a casos rust-anything.
- **Alternativas:** (a) CLI del piloto + rust-anything; (b) jshell + goldens; (c) ambos.
- **Recomendación:** (a).
- **Filas afectadas:** todas las filas
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: el oráculo oficial es el CLI Java del piloto (Java 17) con rust-anything app record/replay. El oráculo jshell + goldens (tools/oracle) queda deprecado y sus escenarios se convierten a casos rust-anything. (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-13 — docs/unit-plan.md aprobado como guía de orden y alcance

- **Estado:** aceptada
- **Evidencia:** docs/unit-plan.md: 77 unidades, 783 filas, 10 olas. Las filas y las olas valen; los apartados Tests/oráculo de cada unidad se sustituyen por casos rust-anything (Q-X-12). Levanta la nota Este plan no está aprobado para implementar.
- **Alternativas:** (a) aprobar con ese reemplazo; (b) seguir sin aprobar.
- **Recomendación:** (a).
- **Filas afectadas:** todas las filas
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: docs/unit-plan.md queda aprobado como guía de orden y alcance; las filas y las olas valen y los Tests/oráculo genéricos de cada unidad se reemplazan por casos rust-anything. (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-14 — Gates de calidad por slice e hito

- **Estado:** aceptada
- **Evidencia:** Replay completo, tests, Clippy -D warnings, fmt, cobertura de producción >=95 % por crate, mutantes nuevos en cada slice, y regresión completa de mutantes y fuzzers en cada hito. Sustituye a A-3 (cobertura 90 % de líneas nuevas).
- **Alternativas:** (a) estos gates; (b) mantener el 90 % de líneas nuevas.
- **Recomendación:** (a).
- **Filas afectadas:** todas las filas
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: gates = replay completo, tests, Clippy -D warnings, fmt, cobertura de producción >=95 % por crate, mutantes nuevos en cada slice y regresión completa de mutantes y fuzzers en cada hito. Sustituye a A-3 (90 % de líneas nuevas). (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-15 — Nombres de los crates: rakka-actor y rakka-actor-typed

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor, crates/rakka-actor-typed; el piloto usaba pekko-actor y pekko-actor-typed.
- **Alternativas:** (a) rakka-*; (b) pekko-*.
- **Recomendación:** (a).
- **Filas afectadas:** todas las filas
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: los crates son rakka-actor y rakka-actor-typed. (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-16 — JDK del oráculo fijo en 17

- **Estado:** aceptada
- **Evidencia:** oracle/ (CLI Java, JDK 17), project/JdkOptions.scala:26 (targetJavaVersion 17). Los mensajes de excepción del JDK forman parte de lo observable y cambian entre versiones: p. ej. URI.scanByte lanza NumberFormatException con `Error at index N in: "…"` en JDK 17.
- **Alternativas:** (a) JDK 17 fijo; (b) JDK 21; (c) ambos.
- **Recomendación:** (a); las grabaciones de JDK 21 de los goldens deprecados no cuentan.
- **Filas afectadas:** AC-PATH-*; AC-UTIL-*; todas las filas con mensajes de excepción del JDK
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: el JDK del oráculo queda fijo en 17, porque los mensajes de excepción del JDK forman parte de lo observable y cambian entre versiones. Las grabaciones de JDK 21 de los goldens deprecados no cuentan. (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-17 — Dominio de entrada de la API pública: &str

- **Estado:** aceptada
- **Evidencia:** Q-PATH-2; la entrada con un sustituto UTF-16 suelto (p. ej. `pekko://sys\ud800@host:2552/user`) es representable en un String de Java y no en un &str de Rust. Caso grabado: ok-user-info-lone-surrogate.
- **Alternativas:** (a) &str y las entradas con sustitutos sueltos quedan fuera de dominio (NOT_APPLICABLE explícito y rechazo explícito en el arnés); (b) UTF-16 en la API.
- **Recomendación:** (a).
- **Filas afectadas:** AC-PATH-*; AC-UTIL-*
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: el dominio de entrada de la API pública es &str; las entradas con sustitutos UTF-16 sueltos (representables en Java, no en Rust) quedan fuera de dominio. En el replay se listan como NOT_APPLICABLE en cases/not-applicable.tsv (con motivo y esta decisión), se informan como "N/N aplicables + K no aplicables" y el arnés las rechaza con un error explícito, nunca con reemplazo lossy. Sustituye a "las cifras del piloto tienen que mantenerse" sólo para ese caso. (Owner (instrucción en la sesión), 2026-11-18)

### Q-X-18 — Procedencia del código: reescritura en sala limpia de lo derivado de fuentes no compatibles o dudosas

- **Estado:** aceptada
- **Evidencia:** Auditoría de procedencia (docs/legal/provenance-audit.md); uri.rs y jstring.rs declaran estar portados de OpenJDK (GPL-2.0 con Classpath exception), ver Q-PATH-6.
- **Alternativas:** (a) sala limpia documentada; (b) revisión legal del código existente.
- **Recomendación:** (a).
- **Filas afectadas:** AC-PATH-*; todo archivo de procedencia dudosa
- **Unidades afectadas:** todas
- **Origen:** transversal
- **Respuesta del Owner:** aceptar: todo el código de rakka derivado de fuentes con licencia no compatible con Apache-2.0, o de procedencia dudosa, se reescribe en sala limpia (auditoría de procedencia, especificación sin código, implementación por un agente que no lee el original ni código GPL, verificación con replay, mutantes y comparación de similitud). Prohibido leer o portar código de OpenJDK u otras fuentes GPL: la conducta del JDK se toma sólo de su documentación pública y del oráculo. No se publica ningún release hasta cerrar todas las reescrituras. (Owner (respuesta al lote 01), 2026-11-18)

Alias: `Q-CFG-1` = `Q-X-1`, `Q-CFG-2` = `Q-X-2`.

## 5. Propuestas por unidad

### Q-ASK-1 — Modelo de Future de ask/gracefulStop/after/retry y tipado del resultado

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** AskSupport.scala:372-388 devuelve Future[Any]; mapTo en el llamador | Cierre 2026-10-31: Clasificacion: arquitectura (modelo async de Rust) con representacion que conserva el contrato (tipos de error y textos). Resuelto por lectura: AskSpec fija tipos y textos exactos solo para entradas invalidas (AskSpec:61-92) y contiene (no afirma el texto) el de AskTimeoutException (AskSpec:94-126).
- **Alternativas:** (a) async fn tipada con Result<R, AskError> sobre tokio; (b) Future<Output=Box<dyn Any>> sin tipado
- **Recomendación:** (a); mensajes de error identicos a Pekko donde el spec los fija (AskSpec:66-69,77,87). Depende de Q-X-3/Q-X-4/Q-X-9. Consecuencias observables: tipo y texto de errores de ask (A3-A5 de AC-ASK-001.2). Bloquea el diseno de la firma publica de ask/gracefulStop/after/retry (AC-ASK-001.*, 003, 004, 007, 008, 010); puede avanzar la validacion de entradas (AC-ASK-001.2 A3-A5) y los textos con tests de unidad sin runtime.
- **Filas afectadas:** AC-ASK-001.1;AC-ASK-001.2;AC-ASK-001.3;AC-ASK-003;AC-ASK-004;AC-ASK-007;AC-ASK-008;AC-ASK-010
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-2 — Ref temporal: path lazy, estados atomicos y texto de error de PromiseRef

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** AskSupport.scala:515-700; PromiseRef.scala:166-172 (condicion length>0, texto "must not be negative") | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato salvo el texto de error (divergencia funcional si se corrige). Resuelto por lectura: PromiseRef.scala:166-172 usa condicion `length > 0` y texto "must not be negative" (0 tambien falla); ningun test lo ejercita (PromiseRefSpec no cubre timeout invalido).
- **Alternativas:** (a) replicar maquina de estados y registro lazy de path; (b) path eager; texto de error: replicar o corregir
- **Recomendación:** (a) replicar; mantener el texto exacto de Pekko (discrepancia condicion/texto documentada). Consecuencias: solo el mensaje de AskPromiseRef con timeout 0/negativo (nunca visto por usuarios de ask, que valida antes). Bloquea solo AC-ASK-010 A5; AC-ASK-002 puede avanzar.
- **Filas afectadas:** AC-ASK-002;AC-ASK-010
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-3 — CircuitBreaker: mapeo de tiempos, ejecutor de listeners y semantica de saturacion de resetTimeout

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CircuitBreaker.scala:723-775 (listeners via executor.execute); 1105-1118 (no satura a maxResetTimeout) | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (replicar) / divergencia funcional solo si se satura. Resuelto por lectura: CircuitBreaker.scala:1105-1118 (la rama `if (nextResetTimeout < maxResetTimeout)` NO actualiza cuando el valor calculado alcanza o supera el maximo, de modo que el resetTimeout se queda en el ultimo valor menor que el maximo y nunca llega a maxResetTimeout).
- **Alternativas:** (a) replicar exacto (incluida la no saturacion); (b) saturar a maxResetTimeout
- **Recomendación:** (a) replicar exacto; (b) solo con autorizacion del Owner. Consecuencias: secuencia de resetTimeout observable por onHalfOpen/onOpen. Bloquea AC-ASK-011.3 A3 y AC-ASK-013 (defaults de config); puede avanzar 011.1, 011.2 y los callbacks (011.4) con maxResetTimeout alto.
- **Filas afectadas:** AC-ASK-011.1;AC-ASK-011.3;AC-ASK-011.4;AC-ASK-013
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-4 — CircuitBreaker: callTimeout=Duration.Zero ignora defineFailureFn; allowlist por FQCN de excepcion

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CircuitBreaker.scala:863-875 (rama sin defineFailureFn) vs 877-907; allowlist por getClass.getName (802-806) | Cierre 2026-10-31: Clasificacion: representacion (allowlist por nombre de tipo) + divergencia funcional si se corrige la rama callTimeout=0. Resuelto por lectura: CircuitBreaker.scala:863-875 (callTimeout == Duration.Zero: todo Failure cuenta, defineFailureFn ignorada) frente a 877-907; ningun test con callTimeout=0 y defineFailureFn.
- **Alternativas:** (a) replicar el comportamiento incluyendo la rama ignorando defineFailureFn; (b) aplicar defineFailureFn tambien con timeout 0. Allowlist: nombre de tipo registrado vs TypeId
- **Recomendación:** (a) replicar (paridad) y registrar la diferencia; allowlist por nombre de tipo en un registro explicito. Consecuencias: breakers con callTimeout=0 ignoran defineFailureFn y allowlist. Bloquea AC-ASK-011.2 A5 y AC-ASK-012 A6; el resto puede avanzar.
- **Filas afectadas:** AC-ASK-011.2;AC-ASK-012
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-5 — API sincrona de CircuitBreaker (withSyncCircuitBreaker bloquea con Await)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CircuitBreaker.scala:436-458,466-480 | Cierre 2026-10-31: Clasificacion: exclusion de alcance prohibida sin autorizacion; representacion (bloquea el hilo). Resuelto por lectura: CircuitBreaker.scala:436-458,466-480.
- **Alternativas:** (a) exponer fn bloqueante (block_on) documentada; (b) proponer exclusion de la variante sync
- **Recomendación:** (a) exponer; prohibido excluir sin autorizacion; marcar la diferencia: bloquea el hilo del runtime. Consecuencias: solo AC-ASK-011.4 (A7); no bloquea nada mas.
- **Filas afectadas:** AC-ASK-011.4
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-6 — CircuitBreakerTelemetry: carga por reflexion (FQCN) y clave de config ausente de reference.conf

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CircuitBreakerTelemetry.scala (provider); grep reference.conf sin `telemetry` | Cierre 2026-10-31: Clasificacion: arquitectura (registro de fabricas, Q-X-2) + representacion (misma clave). Resuelto por lectura: la clave pekko.circuit-breaker.telemetry.implementations no existe en reference.conf (CircuitBreakerTelemetry.scala la lee con getStringList y hasPath).
- **Alternativas:** (a) registro de fabricas por nombre (Q-X-2) leyendo la misma clave; (b) solo API programatica
- **Recomendación:** (a) misma clave `pekko.circuit-breaker.telemetry.implementations`; el trait es @InternalStableApi: exponerlo como API estable para extensores. Consecuencias: AC-ASK-014 solo; sin telemetria el breaker usa el noop. No bloquea el breaker.
- **Filas afectadas:** AC-ASK-014
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-7 — BackoffSupervisor: composicion de strategy y directivas (Restart traducido a Stop)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** BackoffOnRestartSupervisor.scala:57-96; BackoffOnStopSupervisor.scala:57-70 | Cierre 2026-10-31: Clasificacion: arquitectura (modelo de supervision de rakka, AC-SUP-001) con representacion que conserva el contrato. Evidencia nueva: composicion del decider en BackoffOnStopSupervisor.scala:57-70 y BackoffOnRestartSupervisor.scala:56-93 (detallada en AC-ASK-015.6); en onStop un Restart del decider es un reinicio normal inmediato (no hay backoff); en onFailure todo Restart se traduce a Stop+backoff; un `Terminated` de un actor que no es el hijo se reenvia al hijo en onStop (BackoffOnStopSupervisor.scala:72-73) y detiene el supervisor en onFailure (BackoffOnRestartSupervisor.scala:106-110).
- **Alternativas:** (a) replicar el decider compuesto sobre el modelo de supervision de rakka; (b) simplificar a estrategia fija
- **Recomendación:** (a); depende de Q-X-5 (que es un fallo) y del modelo de supervision (AC-SUP-001). Consecuencias observables: que excepcion provoca backoff y cual reinicio inmediato; reenvio de Terminated ajeno. Bloquea AC-ASK-015.2, .3 y .6 (necesitan directiva por fallo del hijo de AC-SUP-001); pueden avanzar AC-ASK-015.1 (opciones y validaciones), .4 (mensajes mientras detenido, parcialmente) y .5 (finalStopMessage) con un hijo que se detiene por su cuenta.
- **Filas afectadas:** AC-ASK-015.1;AC-ASK-015.2;AC-ASK-015.3;AC-ASK-015.4;AC-ASK-015.5
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-8 — API deprecada Backoff / BackoffOptions: propuesta de no portar

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Backoff.scala deprecated since Akka 2.5.22 (BackoffSupervisor.scala:175,220,236) | Cierre 2026-10-31: Clasificacion: exclusion de alcance (solo el Owner puede autorizarla). Resuelto por lectura: Backoff.scala completo (643 lineas) y BackoffSupervisor.scala:45-237,332-395: ninguna semantica propia salvo 5 diferencias de superficie (finalStopMessage ignorado en onFailure, sin withHandlerWhileStopped, propsWithSupervisorStrategy acepta cualquier SupervisorStrategy, constructor publico de BackoffSupervisor, replyWhileStopped Option); no hay un solo test de la API vieja en actor-tests.
- **Alternativas:** (a) portarla; (b) proponer exclusion (solo el Owner puede autorizarla)
- **Recomendación:** (b) proponer exclusion con BackoffOpts como equivalente; la fila sigue en alcance con impl=pending hasta decision. Consecuencias: ninguna para otras filas (AC-ASK-016 es hoja). Bloquea solo la implementacion de AC-ASK-016; si se acepta la exclusion la fila se cierra sin impl. Nada mas depende de esta decision.
- **Filas afectadas:** AC-ASK-016
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-9 — Fachadas Java Patterns/PatternsCS: propuesta de no portar

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Patterns.scala:31-1333 (delegacion pura) | Cierre 2026-10-31: Clasificacion: exclusion de alcance (solo el Owner puede autorizarla). Resuelto por lectura: Patterns.scala completo (1333 lineas) y PatternsTest.java completo: delegacion pura salvo los require de nulos (incluido el defecto de copia "Parameter minBackoff should not be null." tambien para maxBackoff) y el formato "Timeout of PT0.2S expired" de la variante CompletionStage.
- **Alternativas:** (a) portar como modulo de fachada; (b) proponer exclusion
- **Recomendación:** (b) proponer exclusion (API Rust unica); la fila sigue en alcance con impl=pending hasta decision. Consecuencias: ninguna para otras filas (AC-ASK-017 es hoja; AC-ASK-011.5 solo cita la fachada). Bloquea solo la implementacion de AC-ASK-017.
- **Filas afectadas:** AC-ASK-017
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-ASK-10 — Prefijo "requirement failed: " en los mensajes de require (BackoffOpts, CircuitBreaker, RetrySupport, CoordinatedShutdown.addTask, Patterns.retry Java)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Scala `require(cond, msg)` lanza IllegalArgumentException("requirement failed: " + msg) (Predef); BackoffOptions.scala:381-386, CircuitBreaker.scala:163-164, RetrySupport.scala:179-183,377-380, CoordinatedShutdown.scala:566-572,606-614, Patterns.scala:515-882. Los `throw new IllegalArgumentException(msg)` directos (AskSupport, PromiseRef, Resizer, OptimalSizeExploringResizer, CoordinatedShutdown.phasesFromConfig/topologicalSort/timeout) no llevan prefijo. Ningun test de actor-tests fija el texto completo de un `require` de este grupo (grep sobre "minBackoff must", "Unknown phase").
- **Alternativas:** (a) replicar el texto con prefijo; (b) texto base sin prefijo; (c) tipo de error propio con el texto base y sin prefijo
- **Recomendación:** (c) con el texto base contractual de cada fila (sin prefijo); el prefijo es un artefacto de Predef, no de Pekko. Consecuencias observables: solo el Display del error de validacion; nada bloquea y todo puede avanzar. Si el Owner quiere paridad textual estricta de los require, elegir (a).
- **Filas afectadas:** AC-ASK-009.1;AC-ASK-009.2;AC-ASK-011.3;AC-ASK-015.1;AC-ASK-016;AC-ASK-017;AC-CS-003.1
- **Unidades afectadas:** ASK
- **Origen:** classic-patterns

### Q-CELL-3 — Uso del contexto/ActorRef::self tras terminar el actor

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-tests/src/test/scala/org/apache/pekko/actor/ActorLifeCycleSpec.scala:193-230 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:247-276 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:240-244 ; actor-tests/src/test/scala/org/apache/pekko/serialization/SerializeSpec.scala:178-189
- **Alternativas:** (a) las operaciones sobre el contexto capturado devuelven Err(Terminated) o se ignoran con dead letters / (b) prohibir por lifetime (no capturable)
- **Recomendación:** (b) donde el borrow checker lo garantice y (a) para refs clonadas; el contexto de Pekko no se anula tras terminar [2026-10-31 cierre documental] Clasificación: representación. Incertidumbre resuelta leyendo: Pekko NO anula el contexto tras terminar (ActorLifeCycleSpec.scala:210-213) y no es serializable (ActorCell.scala:243-244); la propuesta (b) (no capturable por lifetime) más (a) para refs clonadas es compatible. Consecuencia: capturar `ActorRef` clonado tras la parada manda a dead letters, como Pekko. Queda sólo la aprobación del Owner. Bloquea: nada de la documentación; el cierre de `validation` de AC-CELL-019. Puede avanzar: todo.
- **Filas afectadas:** AC-CELL-019
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CELL-4 — Texto de los eventos Debug que incluyen toString de actor/envelope/ref ("started (<actor>)", "received AutoReceiveMessage <envelope>")

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:569-570,655-656 ; actor-tests/src/test/scala/org/apache/pekko/event/LoggingReceiveSpec.scala:196-199,272-277
- **Alternativas:** (a) usar el nombre de tipo Rust y Debug del envelope / (b) formato Scala exacto "Envelope(msg,sender)" / (c) campo estructurado
- **Recomendación:** (b) para el prefijo fijo ("started (", "received AutoReceiveMessage Envelope(") y (a) para el resto; documentar la diferencia [2026-10-31 cierre documental] Clasificación: representación. Consecuencia: los specs de LoggingReceiveSpec comparan por prefijo ("received AutoReceiveMessage Envelope(PoisonPill", "now supervising TestActor[…]"); basta fijar prefijos y formato `Envelope(<msg>,<sender>)`. Bloquea: `validation` de AC-CELL-023 (impl puede avanzar). Puede avanzar: el resto de CELL.
- **Filas afectadas:** AC-CELL-023
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CELL-5 — Modos de test serialize-messages y serialize-creators (ida y vuelta de mensajes y args de Props)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:171-225 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala:279-306 ; actor/src/main/resources/reference.conf:129-140 ; actor-tests/src/test/scala/org/apache/pekko/serialization/SerializeSpec.scala:308-361 ; actor-tests/src/test/scala/org/apache/pekko/actor/dungeon/DispatchSpec.scala:30-41 ; docs/inventory/contracts/classic-io-ser.md (AC-SER-008.1/008.2)
- **Alternativas:** (a) implementar como hook opcional detrás de feature de test cuando exista la unidad de serialización / (b) omitir / (c) comprobación en tiempo de compilación (Serialize bound)
- **Recomendación:** (a), depende de AC-SER y de Q-X-3; hasta entonces las filas quedan en alcance con impl=pending [2026-10-31 cierre documental] Clasificación: arquitectura (modo de pruebas opcional) y exclusión parcial. Resuelto leyendo: el algoritmo vive en AC-SER-008.1/008.2 (classic-io-ser); AC-CELL-028/029 son sólo los puntos de integración (sendMessage / makeChild, antes de reservar el nombre) y se definen como fachadas. Consecuencia: sin SER no hay hook; con Box<dyn Any> sólo se verifican tipos registrados (ver Q-SER-4). Bloquea: `impl` de AC-CELL-028/029 hasta que exista SER. Puede avanzar: todo CELL.
- **Filas afectadas:** AC-CELL-028 ; AC-CELL-029
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CELL-12 — Receive timeout: cómo un mensaje del usuario declara NotInfluenceReceiveTimeout, y la forma Option<Duration> de set_receive_timeout y receive_timeout (Duration.Undefined frente a Duration.Inf)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:164 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:75-103 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/ReceiveTimeout.scala:36-47,50-72,88-93 ; actor-tests/src/test/scala/org/apache/pekko/actor/ReceiveTimeoutSpec.scala:180-327 ; crates/rakka-actor/src/actor/receive_timeout.rs
- **Alternativas:** Marca: (a) registro por tipo en el ActorSystem o en Props (el mensaje no cambia) / (b) envoltorio del runtime NotInfluenceReceiveTimeout(msg) que receive ve desenvuelto / (c) trait marcador con envío propio (cambia tell). Forma: (d) Option<Duration> con None para Undefined e Inf, conducta actual / (e) un tipo propio con Undefined, Infinite y Finite(Duration), que receive_timeout() devuelve tal como se fijó / (f) Option<Duration> y un centinela público Duration::MAX para Inf
- **Recomendación:** (a) y (d). (d) implementada provisionalmente: las dos apagan la espera igual en Pekko (checkReceiveTimeout sólo programa una FiniteDuration); la diferencia observable es que receive_timeout() no distingue Inf de Undefined. Marca sin implementar: sólo Identify no reinicia la espera; un mensaje del usuario siempre la reinicia, así que las aserciones de ReceiveTimeoutSpec con TransparentTick no se portan, y al implementarla vuelve el contador State.version (un cambio de ajuste durante un mensaje que no influye rearma). Afecta a la misma marca de timers (Q-T-TMR-2, Typed)
- **Filas afectadas:** AC-CELL-017
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CELL-13 — Receive timeout: el ReceiveTimeout se envía desde el dispatcher por defecto del sistema, no desde el del actor

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/ReceiveTimeout.scala:74-78 ; crates/rakka-actor/src/actor/scheduler.rs deliver ; crates/rakka-actor/src/actor/receive_timeout.rs check_receive_timeout
- **Alternativas:** (a) que el Scheduler reciba el dispatcher de la celda para este envío, cuando Props o la configuración puedan elegir dispatcher / (b) hacerlo ya con una variante interna de schedule_once / (c) aceptar la divergencia
- **Recomendación:** (a), sin implementar. Hoy no es observable: todo actor del usuario corre en el dispatcher por defecto (Props no elige dispatcher) y los que corren en el interno no fijan timeout, así que no hay RED posible por la API pública. Dejaría de serlo con la selección de dispatcher (un actor en un dispatcher propio recibiría el envío desde el por defecto)
- **Filas afectadas:** AC-CELL-017
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CELL-14 — InterruptedException lanzada por dequeue o hasMessages de la cola del usuario durante un turno

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/ForkJoinExecutorConfigurator.scala:82-88 (`exec`: `case _: InterruptedException => Thread.currentThread.interrupt(); false`, sin llamar al uncaughtExceptionHandler, que sí recibe cualquier otro Throwable) ; actor/src/main/scala/org/apache/pekko/dispatch/Mailbox.scala:262-272 (`run`: lo que lance `dequeue` sale tras el `finally`, que llama a `registerForExecution`, y ahí a `hasMessages`) ; actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:877-880 (el caso que agrupa `NonFatal(_)`, `_: InterruptedException`, `_: NotImplementedError` y `_: ControlThrowable` hace `log.error(cause, "Uncaught error from thread [{}]", thread.getName)`) ; crates/rakka-actor/src/actor/cell.rs `run_mailbox`, `report_uncaught`
- **Alternativas:** (a) conducta actual: publicar "Uncaught error from thread" como con cualquier otro fallo del turno (igual que Pekko con thread-pool-executor; distinto del fork-join por defecto) / (b) no publicar nada cuando lo que escapa del turno es InterruptedException (igual que el fork-join; distinto de thread-pool-executor) / (c) distinguirlo según el executor configurado
- **Recomendación:** Sin recomendación: (a) es la conducta actual, anterior a este slice (#452), sin cambios. Observado (sonda desechable, JDK 17, Pekko 2.0.0, 5 corridas por combinación; Rakka, 5 corridas; no grabado): con `dequeue` los dos pierden el mensaje y procesan los siguientes; con `hasMessages` los dos dejan el mensaje que excede el turno en cola hasta el siguiente envío. Pekko con el dispatcher por defecto y con un fork-join de un hilo no publica ningún Error; con thread-pool-executor publica "Uncaught error from thread", como Rakka. Flag del hilo: con el fork-join de un hilo, tras `dequeue` los tres mensajes siguientes ven isInterrupted=true (los envíos posteriores ya no); en el resto no se observó. Impacto: sólo una MessageQueue propia que lance esa excepción; cambia un evento Error publicado, no la entrega. Falta decidir si el silencio del fork-join es semántica de interrupción de hilos (excluida por la instrucción citada en Q-CELL-2) o conducta observable a preservar. La decisión de Q-CELL-2 registrada el 2026-11-28 no cubre ésta
- **Filas afectadas:** AC-CELL-013.1
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CELL-16 — Listas intrusivas de SystemMessage (LatestFirst/EarliestFirstSystemMessageList) no aplicables

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/sysmsg/SystemMessage.scala:29-197,274 ; E-19: consolidación T1 (fuera del repositorio) campaign-b/consolidation/divergences-T1.tsv:20 y PEKKO-FIRST-T1.md:32,90, ratificación propuesta NEW-A2-1 (a) en owner-response-T1.tsv:31; no verificable desde este repositorio
- **Alternativas:** (a) no se portan: son `private[pekko]`; el equivalente es el enum SystemMessage + SystemQueue (Q-MBX-5) y se prueba lo observable (orden de drenaje, NoMessage, un mensaje nunca para dos actores) / (b) portar la estructura intrusiva
- **Recomendación:** (a) (E-19). SystemMessageListSpec no se porta. AC-CELL-014 sigue partial: necesita además el uid en Failed (compartido con AC-SUP-002; Q-SUP-16 HOLD)
- **Filas afectadas:** AC-CELL-014
- **Unidades afectadas:** CELL
- **Origen:** classic-cell

### Q-CFG-14 — Includes de HOCON sin classpath: `include "x"`, `classpath(...)`, `url(...)`, `file(...)` y `required(...)` en rakka

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** reference.conf:11 (`include "version"`); casos grabados INC-01..04 (include ausente se ignora; `required("x")` ausente falla con `IO` y la lista de tres intentos `.conf/.json/.properties` con el texto `resource not found on classpath`); `Config.parseString` de Typesafe Config 1.4.9 con Pekko 2.0.0 (JDK 17). Sin medir: los mensajes de `required(file(..))`, `required(classpath(..))` y `url(..)`.
- **Alternativas:** (a) `include "x"` y `classpath("x")` buscan en una tabla de recursos embebidos que pasa quien llama (`parse_string_with`); `file("p")` lee del sistema de archivos; `url(..)` no se admite; un `required` ausente falla con el texto medido (el de `file` es una suposición sin medir). (b) además un directorio de búsqueda configurable para los nombres sin envoltorio. (c) sólo ignorar todos los includes.
- **Recomendación:** (a). Clasificación: arquitectura (no hay classpath en Rust; Q-CFG-6 (a) lo descarta). Consecuencias observables: un `include` que en la JVM resolvería por classpath se ignora o falla según `required`. Bloquea: nada; las filas quedan `partial` hasta medir los mensajes de file/url.
- **Filas afectadas:** AC-CFG-001, AC-CFG-017.6
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-16 — Sobrescritura de la configuración por variables de entorno con prefijo (completa Q-CFG-6 (a), que no fija el prefijo)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Q-CFG-6 (a): `application.conf` del directorio de trabajo + variables de entorno con prefijo + reference.conf embebido. Typesafe Config no tiene prefijo propio: sólo `${VAR}` / `${?VAR}` (casos SUB-08, SUB-09) y, con la propiedad de sistema `config.override_with_env_vars`, las variables `CONFIG_FORCE_*`.
- **Alternativas:** (a) sólo sustituciones `${VAR}` y `${?VAR}` (hecho en P07) y ninguna sobrescritura automática. (b) la convención de Typesafe: con un indicador, `CONFIG_FORCE_a_b__c=1` sobrescribe `a.b-c`. (c) un prefijo propio (`RAKKA_`) con `__` como separador de ruta.
- **Recomendación:** (a). Clasificación: arquitectura. Consecuencias observables: con (a) un despliegue no puede cambiar claves sin editar el archivo. P07 implementa (a); `Config::load` no lee variables con prefijo.
- **Filas afectadas:** AC-CFG-001
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-17 — Texto, tipo y lugar del error de `serialize-messages=on` / `serialize-creators=on` (concreta Q-CFG-11 (a), aceptada con cambios: error de configuración hasta que exista AC-SER)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Q-CFG-11: con la opción en `on` el arranque falla con un error de configuración. Pekko 2.0.0 acepta ambas claves en `on` (casos del oráculo `SET-SER serialize-messages = on`, `serialize-creators = on` y las dos: `ok SerializeAllMessages=true ..`), de modo que no hay texto de Pekko que copiar; la decisión no fijó el texto ni el lugar del error entre los demás.
- **Alternativas:** (a) `ConfigurationException` `pekko.actor.serialize-messages=on is not supported yet: the serialization checks need the serialization module (AC-SER).` (la clave de `serialize-creators` si sólo ésta está en `on`), devuelta por `Settings::new` después de todos los demás errores, también del chequeo de versión. (b) el mismo error antes de leer el resto de las claves. (c) un tipo de error propio (`SettingsError::Unsupported`) en lugar de `ConfigurationException`.
- **Recomendación:** (a). Clasificación: representación. Consecuencias observables: sólo el texto de un arranque con la opción en `on`; los tres casos del oráculo con `on` no se comparan (`PENDING` en `config_settings_cases.rs`) y se prueban con tests unitarios. Bloquea: nada; AC-CFG-010 queda `partial` hasta AC-SER.
- **Filas afectadas:** AC-CFG-010, AC-CFG-002
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-18 — Mensajes de `checkValid` que dependen del orden de un HashMap de la JVM y del origen de una clave ausente

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Medido con `new ActorSystem.Settings(..)` y no grabado: `expecting: object with keys [lifecycle, unhandled, receive, fsm, router-misconfiguration, autoreceive, event-stream]` (orden de iteración del HashMap de Typesafe Config 1.4.9 para `pekko.actor.debug`) y `String: 783: pekko.actor.debug.receive: No setting at 'pekko.actor.debug.receive', expecting: string` (origen = el del objeto padre en la config comprobada: una línea, un rango como `String: 3-112` al fusionar dos archivos, o la ruta del jar para `version.conf`). Rust: claves en orden alfabético y `String: 1-132` (origen de la raíz). Q-CFG-4 (aceptada) pide los mensajes de Config 1.4.9 como contrato.
- **Alternativas:** (a) conservar el texto de Rust (claves ordenadas, origen de la raíz) y documentarlo como divergencia de texto, no de categoría ni de clave citada. (b) reproducir el orden de iteración del HashMap de Java (`String.hashCode`, capacidad de la tabla) y el origen del objeto padre. (c) no listar las claves esperadas.
- **Recomendación:** (a). Clasificación: representación. Consecuencias observables: sólo el texto de `ValidationFailed` cuando un objeto de la config es de otro tipo o falta una clave; con (b) el texto coincide con la JVM a cambio de simular el HashMap. Bloquea: nada; las filas quedan `partial`.
- **Filas afectadas:** AC-CFG-002, AC-CFG-019
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-19 — Reference contra el que `Settings::new` valida la configuración (¿incluye el de pekko-actor-typed?)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Pekko valida contra `ConfigFactory.defaultReference(classLoader)`: todos los `reference.conf` del classpath. Con `pekko-actor-typed` presente, una configuración sin `pekko.use-slf4j` ni las claves de typed falla con `ValidationFailed` (caso del oráculo: la base de todos los casos `SET-*` es typed sobre actor). `Settings::new` valida contra `Config::default_reference()` (sólo `pekko-actor`) porque `rakka-actor-typed` aún no existe.
- **Alternativas:** (a) validar sólo contra el reference de `pekko-actor` mientras `rakka-actor-typed` no aporte el suyo (las claves extra de typed se aceptan). (b) `Settings::new_with_reference(name, config, reference)` y que Typed pase el fusionado. (c) validar siempre contra typed sobre actor.
- **Recomendación:** (a). Clasificación: arquitectura. Consecuencias observables: una configuración de Typed sin las claves de typed no se rechaza hasta que Typed pase su reference (b). Bloquea: nada; reversible.
- **Filas afectadas:** AC-CFG-002, AC-CFG-019
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-31 — Error de un nombre de clase no registrado: ClassNotFoundException que lleva el nombre (corrige la redacción de Q-X-2 y de Q-CFG-9 (a))

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Q-X-2 (aceptada con cambios, 2026-11-18) dice "el error de nombre no registrado es ConfigurationException del crate, como en Pekko" y Q-CFG-9 (a) "un error de configuración que nombra la clase"; en Pekko 2.0.0 no es así para DynamicAccess ni para el proveedor. ReflectiveDynamicAccess.getClassFor usa Class.forName (ReflectiveDynamicAccess.scala:44) y devuelve Failure(ClassNotFoundException) (DynamicAccessSpec.scala:50-57). ActorSystemImpl carga el proveedor con dynamicAccess.createInstanceFor[ActorRefProvider](ProviderClass, arguments).get y su catch solo detiene el scheduler y relanza la misma excepción (ActorSystem.scala:996-1011). Medido con el oráculo (Pekko 2.0.0, JDK 17, casos da-0014..da-0017 de la familia dynamic-access): pekko.actor.provider = foo.NonExisting, org.apache.pekko.remote.RemoteActorRefProvider y org.apache.pekko.cluster.ClusterActorRefProvider lanzan ClassNotFoundException con el FQCN como mensaje; LocalActorRefProvider crea el sistema. Los consumidores que envuelven el fallo de carga lo hacen con tipos distintos: Dispatchers lo envuelve en ConfigurationException (Dispatchers.scala:274-281, MessageDispatcherConfigurator); Mailboxes, al cargar un tipo de requirement, en ConfigurationException (Mailboxes.scala:86-96) y, al crear el MailboxType, en IllegalArgumentException (Mailboxes.scala:235-243). El configurador de la estrategia del guardián tampoco envuelve: guardian-supervisor-strategy = no.SuchStrategy lanza java.lang.ClassNotFoundException con el nombre (ActorRefProvider.scala:517-520; MBX-GRD-06), así que el «como en Pekko» de Q-X-2 es inexacto también aquí; Rakka devuelve ConfigurationException, como dice Q-X-2.
- **Alternativas:** (a) Dos capas. Capa 1: FactoryRegistry::lookup (y create) devuelve un error ClassNotFound, equivalente a ClassNotFoundException, que lleva el nombre; el registro no usa ConfigurationException. Capa 2: cada consumidor transforma el error como Pekko 2.0.0: la resolución del proveedor lo propaga sin envolver; Dispatchers (y el requirement de Mailboxes) lo envuelven en ConfigurationException y la creación del MailboxType en IllegalArgumentException, cuando se implementen (otras unidades; queda anotado en sus filas). Se mantienen Q-X-2 (A) y Q-CFG-9 (c). (b) Mantener el texto literal de Q-X-2 y de Q-CFG-9 (a): el registro y la resolución del proveedor devuelven ConfigurationException (diferencia deliberada con Pekko para el proveedor, que el oráculo no confirma).
- **Recomendación:** (a). Clasificación: comportamiento observable (tipo de error). Consecuencia: un proveedor desconocido, remote o cluster falla con el tipo y el mensaje de Pekko; Cada consumidor que Pekko envuelve conserva su tipo (ConfigurationException en Dispatchers; IllegalArgumentException al crear un MailboxType). Bloquea: AC-CFG-016, AC-CFG-008 y AC-SYS-008 (cierre, quedan partial); puede avanzar: el resto. Reversible.
- **Filas afectadas:** AC-CFG-008;AC-CFG-016;AC-SYS-008
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-32 — BootstrapSetup sin classLoader ni defaultExecutionContext (campos de la JVM sin equivalente en Rust)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** BootstrapSetup tiene cuatro campos (ActorSystem.scala:160-178): classLoader, config, defaultExecutionContext y actorRefProvider, con sus withers. ActorSystem.apply usa classLoader (findClassLoader() por defecto) y defaultExecutionContext (ActorSystem.scala:278-281). En Rust no hay ClassLoader (la carga por nombre es el registro de Q-X-2 y FactoryRegistry; Q-SYS-6, propuesta, recomienda no tener sobrecargas con ClassLoader) y el tipo del ejecutor lo define AC-DSP-006 (Q-X-4). Medido con el oráculo (casos BS-15 y BS-16, no producidos por Rust): withClassloader y withDefaultExecutionContext devuelven una copia que guarda el valor.
- **Alternativas:** (a) BootstrapSetup tiene por ahora solo `config` y `actorRefProvider`; `classLoader` no existe (registro de fábricas) y `defaultExecutionContext` se añade con AC-DSP-006 cuando exista el tipo del ejecutor. (b) Tipos opacos sin efecto (`ClassLoaderHandle`, `ExecutorHandle`) que se guardan y se devuelven. (c) Excluir los dos campos (requiere autorización explícita del Owner).
- **Recomendación:** (a). Clasificación: arquitectura y exclusión de alcance parcial. Consecuencia observable: no existen `withClassloader` ni `withDefaultExecutionContext`; el resto de BootstrapSetup se comporta como Pekko. Bloquea: el cierre de AC-CFG-015 (queda partial); puede avanzar: lo demás. Reversible.
- **Filas afectadas:** AC-CFG-015;AC-SYS-001.2;AC-DSP-006
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-33 — Orden y nombres de ActorSystemSetup.toString (Display)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorSystemSetup.toString lista `setups.keys.map(_.getName).mkString(",")` (ActorSystemSetup.scala:94). `setups` es un Map inmutable de Scala: con hasta cuatro setups conserva el orden de inserción (un setup reemplazado conserva su posición; casos TS-03..TS-06 del oráculo), y desde cinco es un HashMap ordenado por `Class.hashCode`, que depende de la identidad del objeto Class y cambia entre ejecuciones de la JVM: no es reproducible. Los nombres son nombres de clase de Java; en Rust cada tipo declara el suyo con `Setup::class_name()` (BootstrapSetup devuelve `org.apache.pekko.actor.BootstrapSetup`) y por defecto es `std::any::type_name`.
- **Alternativas:** (a) Orden de inserción siempre, con `class_name()` por tipo. (b) Orden alfabético de los nombres. (c) No ofrecer `Display` (solo `Debug` sin contrato).
- **Recomendación:** (a). Clasificación: comportamiento observable menor (solo diagnóstico). Consecuencia: con más de cuatro setups el orden de Pekko no es reproducible y Rust usa el de inserción; con cuatro o menos coincide con Pekko. Bloquea: nada. Reversible.
- **Filas afectadas:** AC-CFG-015
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-34 — Un `Custom` de `BootstrapSetup.withActorRefProvider` se lee por su `identifier` y queda como el nombre de clase `custom` (bug de Pekko 2.0.0)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Custom(fqcn) tiene identifier "custom" (ActorSystem.scala:118) y Settings lee el proveedor del setup con `setup.get[BootstrapSetup].flatMap(_.actorRefProvider).map(_.identifier).getOrElse(getString("pekko.actor.provider"))` (ActorSystem.scala:411-414) y lo pasa por `ProviderSelection(providerSelectionSetup)` (ActorSystem.scala:417): "custom" no es ninguno de los nombres conocidos y vuelve a ser `Custom("custom")`, así que se pierde la clase. Caso grabado as-0037 (PR-06): `BootstrapSetup().withActorRefProvider(Custom("other.ActorRefProvider"))` da `identifier=custom ProviderClass=custom HasCluster=false`; con Local, Remote o Cluster (as-0034..as-0036, PR-03..05) la selección sí se conserva, y por texto (`pekko.actor.provider = other.ActorRefProvider`, ps-0006) tampoco se pierde. Parece un bug de Pekko 2.0.0: nada documenta esa pérdida.
- **Alternativas:** (a) Reproducir el comportamiento de Pekko 2.0.0 (Q-X-11): un `Custom` del setup acaba como la clase `custom`; el código lleva un comentario que lo marca como paridad deliberada. (b) Conservar el FQCN del `Custom` del setup (corrige el bug; es una diferencia deliberada con Pekko que el oráculo no confirma).
- **Recomendación:** (a). Clasificación: comportamiento observable (bug de Pekko reproducido). Consecuencia: un proveedor personalizado solo es utilizable por configuración de texto, no por `BootstrapSetup`, como en Pekko 2.0.0. Bloquea: el cierre de AC-CFG-015 y AC-CFG-008 (quedan partial); puede avanzar: el resto. Reversible.
- **Filas afectadas:** AC-CFG-015;AC-CFG-008
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-35 — `toString` de `Deploy`: formato de `Config.toString`, orden de los tags y texto del router

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** `Deploy.toString = s"Deploy($path, $config, $routerConfig, $scope, $dispatcher, $mailbox, $tags)"` (Deployer.scala:163). Medido en la JVM (sonda fuera del corpus, JDK 17 y JDK 27 idénticos): `Deploy(/a, Config(SimpleConfigObject({"a":5,"apple":2,"b":4,"mango":3,"zebra":1})), NoRouter, NoScopeGiven, , , Set())`; las claves de la configuración salen ordenadas (no dependen de un HashMap), con la forma `Config(SimpleConfigObject(` + render conciso + `))`. Lo que sí no es determinista o no es de este crate: (1) los `tags` son un `Set` de Scala, que con más de 4 elementos sale en orden de hash; (2) el texto de un router real (`RoundRobinPool(...)`) lo define el módulo de routing (P37); (3) el texto de los scopes. Hoy `Deploy` solo tiene `Debug`; ningún caso graba `toString`. Una versión anterior de este plan atribuyó el problema al orden de claves de la JVM: no es cierto, lo desmiente la medición.
- **Alternativas:** (a) `Display` con el formato exacto de Pekko, claves ordenadas, tags en orden de inserción hasta 4 y ordenados desde 5 (divergencia documentada), router por su nombre de clase hasta P37. (b) No implementar `Display`: `toString` queda fuera del contrato de Rust y se documenta. (c) `Display` propio y legible, sin pretender el formato de Pekko.
- **Recomendación:** (a). Clasificación: texto de diagnóstico, no comportamiento de datos. Consecuencia: `toString` solo se compara en los casos con config, router y tags deterministas; AC-CFG-013 queda `partial` hasta que el Owner decida. Bloquea: el cierre de AC-CFG-013; puede avanzar: todo el comportamiento de datos. Reversible. Propuesta de sustitución por la instrucción del Owner del 2026-11-20: Q-X-21 (paridad observable estricta); esta ficha se conserva por trazabilidad.
- **Filas afectadas:** AC-CFG-013
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-36 — Orden en que `Deployer` despliega las entradas de `pekko.actor.deployment` cuando varias claves dan el mismo path

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Pekko 2.0.0 itera `config.root.asScala` (Deployer.scala:236-241) y llama a `deploy` por entrada; si dos claves dan el mismo path tras `split("/").drop(1)` (p. ej. `/svc`, `/svc/` y `/svc//`, o una clave sin `/` inicial) gana la última desplegada. `SimpleConfigObject.entrySet()` (Typesafe Config 1.4.9, comprobado con `javap`) construye un `java.util.HashSet` de `SimpleImmutableEntry`, así que el orden es el de un `HashSet` cuyo hash mezcla el de la clave y el del valor de cada entrada (más el tamaño de la tabla). Medido en el oráculo (`docs/evidence/slices/p10-from-settings-collisions-probe.java`, 99 conjuntos de 2 a 4 claves en colisión, con el dispatcher de cada entrada igual a su clave): el ganador no depende del orden en que se escribe la configuración (0 de 99), y el último en orden alfabético de claves (lo que daría el `BTreeMap` de Rust) difiere del ganador de Pekko en 53 de los 99. Corrección a la primera medición, que atribuía el orden solo a las claves: el ganador depende también de los valores (`docs/evidence/slices/p10-from-settings-value-dependence-probe.java`: las mismas tres claves `/svc`, `/svc/`, `/svc//` con dispatchers `d1,d2,d3` dan `/svc`, con `aaa,bbb,ccc` dan `/svc//` y con `x,y,z` dan `/svc/`). Un modelo con un `HashMap` de las claves acierta 47 de 99 (azar). Hoy `Deployer::from_settings` despliega en orden alfabético de claves (`BTreeMap` de `Config`) y gana la última. Casos grabados: CO-01 a CO-03 coinciden con Pekko por casualidad; CO-04 y CO-05 divergen y quedan pendientes en el gemelo Rust. El mismo orden decide también **qué error se informa cuando varias entradas son inválidas** (medido por el revisor independiente): con `/a`, `/b` y `/c` con `dispatcher` de tipo incorrecto Pekko informa `String: 4:` y Rust `String: 2:`; con tres paths inválidos `/a b`, `/c d`, `/e f` Pekko informa `[e f]` y Rust `[a b]`. No hay casos grabados de esto.
- **Alternativas:** (a) Orden alfabético de claves, gana la última: es lo implementado, sencillo y determinista; difiere de Pekko cuando varias claves dan el mismo path (53 de 99 en la medición). (b) Reproducir el orden de Pekko: emular `HashSet` de entradas de Java (hash de clave XOR hash del valor, es decir `hashCode` de cada `ConfigValue` de Typesafe Config, objetos anidados incluidos, y el tamaño de la tabla), validado con fuzz diferencial; paridad exacta pero acoplada a internos de Typesafe Config 1.4.9 y de `HashSet`, y de coste alto. (c) Rechazar las colisiones con un error: descartada por el Owner (Pekko las acepta). (d) Otra regla determinista (p. ej. gana la clave más corta, la más larga o la primera): igual de ajena a Pekko que (a).
- **Recomendación:** (a) mientras ninguna configuración real tenga claves en colisión, que son casi seguro errores de configuración (barras finales o clave sin `/` inicial); (b) solo si el Owner quiere paridad total. Clasificación: divergencia funcional acotada a configuraciones ambiguas. Bloquea: el cierre de AC-CFG-012.1; puede avanzar: todo el resto. Reversible. Propuesta de sustitución por la instrucción del Owner del 2026-11-20: Q-X-21 (paridad observable estricta); esta ficha se conserva por trazabilidad.
- **Filas afectadas:** AC-CFG-012.1
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-42 — Tamaños en memoria con exponentes de cientos de millones

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Sondeo con Typesafe Config 1.4.9 (JDK 17; no grabado): `1e-2147483647 B`, `1e-646456000 B`, `1e646456000 B` y `1e2147483647 B` dan ArithmeticException «BigInteger would overflow supported range»; `1e-30000000 B` da 0 tras 7 s; `1e-300000000 B` no terminó en 3 min. Rakka responde 0 al instante con exponente negativo y «Could not parse size-in-bytes number» si el exponente añadiría más de 10000000 ceros. `docs/evidence/slices/classic-s100-slice7b-int-8.md`
- **Alternativas:** (a) diferencia aceptada: Rakka no reproduce cómputos de minutos ni el límite interno de BigInteger; (b) reproducir la excepción a partir de un límite fijado por Rakka; (c) mantener AC-CFG-017.3 `partial`
- **Recomendación:** (a)
- **Filas afectadas:** AC-CFG-017.3
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CFG-43 — Fuentes de load que Q-CFG-6 (a) no nombra: application.json y application.properties

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:280 (Pekko: `ConfigFactory.load(cl)` cuando el BootstrapSetup no trae config). Qué fuentes lee `load` (application.conf, .json, .properties) y en qué orden es comportamiento de Typesafe Config 1.4.9, no de Pekko: evidencia pendiente (caso del oráculo por su API pública; INC-01..04 son de `include` y no valen). `ActorSystem.scala:280` sólo evidencia la llamada a `load`. Los tres formatos de load son `.conf`, `.json` y `.properties`; los tres usos de `PropertiesParser` que propone `AC-CFG-001-plan.md:87` (campaña T1 externa) son otros: overrides `CONFIG_FORCE_`, propiedades de sistema y `application.properties`; JSON no lo usa. Un parser compartido es diseño propuesto, no internos verificados de Typesafe Config; su comportamiento y la conversión de claves quedan pendientes del oráculo. Rust hoy no lo cubre: crates/rakka-actor/src/actor/system_from_config.rs:140
- **Alternativas:** (a) `.json` y `.properties` completos; el lector de `.properties` se escribe en sala limpia (Q-X-18); un `PropertiesParser` compartido por los tres usos propuestos es diseño a confirmar con el oráculo / (b) sólo `.conf` (divergencia individual)
- **Recomendación:** (a), provisional hasta la evidencia del oráculo. Q-CFG-6 (a) no se reabre; Q-CFG-14 (HOLD) y Q-CFG-16 siguen aparte
- **Filas afectadas:** AC-CFG-001
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation

### Q-CS-1 — Fases: errores de config/validacion como Result y orden entre fases independientes

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CoordinatedShutdown.scala:329-330,347-350,566-572; test solo comprueba tipo IllegalArgumentException | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (Result) + divergencia funcional menor (orden determinista entre ramas independientes). Resuelto por lectura: CoordinatedShutdown.scala:337-364 (DFS sobre `Set`, `result.reverse`); CoordinatedShutdownSpec:72-119 compara solo restricciones.
- **Alternativas:** (a) Result::Err con mismos mensajes; (b) panic. Orden de ramas independientes: arbitrario vs determinista
- **Recomendación:** (a) Result con mensajes de Pekko; orden determinista (BTreeSet) documentado como diferencia (Pekko usa Set sin orden). Consecuencias: orden entre fases independientes (no afirmado) y texto de errores de configuracion. Bloquea AC-CS-001.1/.2, 003.1; puede avanzar el resto.
- **Filas afectadas:** AC-CS-001.1;AC-CS-001.2;AC-CS-003.1
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-CS-2 — Modelo de tareas de apagado: identidad por objeto, cancelacion, paralelismo y Future compartido

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CoordinatedShutdown.scala:405-533,722-785 | Cierre 2026-10-31: Clasificacion: arquitectura (modelo de tareas con estado atomico y Future compartido). Resuelto por lectura: CoordinatedShutdown.scala:405-533,722-785.
- **Alternativas:** (a) replicar el modelo (tarea = Arc con estado atomico, Future compartido); (b) simplificar a lista de tareas
- **Recomendación:** (a); depende de Q-X-4 (runtime) y Q-X-9 (Done). Consecuencias: cancelacion, duplicados y concurrencia (CoordinatedShutdownSpec:170-363). Bloquea AC-CS-003.2, 004.1-.3, 008, 009.
- **Filas afectadas:** AC-CS-003.2;AC-CS-004.1;AC-CS-004.2;AC-CS-004.3;AC-CS-008;AC-CS-009
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-CS-3 — Fases de cluster predefinidas sin cluster (vacias en local)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** reference.conf:1346-1397; CoordinatedShutdownSpec:123-139 | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (fases de cluster vacias). Resuelto por lectura: reference.conf y CoordinatedShutdownSpec:123-139 (afirma la lista completa).
- **Alternativas:** (a) mantener todas las fases (paridad de orden y nombres); (b) proponer quitar las de cluster (no autorizado)
- **Recomendación:** (a): el spec afirma la lista completa; cluster queda fuera del modulo pero las fases se mantienen. Consecuencias: nombres y orden de fases. Bloquea AC-CS-002.
- **Filas afectadas:** AC-CS-002
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-CS-4 — Identificador estable de Reason y claves reason-overrides

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** reference.conf:1282-1291 (clave = nombre de clase JVM); CoordinatedShutdown.scala:206-213 | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (identificador estable). Resuelto por lectura: CoordinatedShutdown.scala:206-213 (`r.getClass.getName`, p. ej. "org.apache.pekko.actor.CoordinatedShutdown$ClusterDowningReason$"); CoordinatedShutdownSpec:528-533 solo prueba ClusterDowningReason.
- **Alternativas:** (a) cada Reason expone una cadena estable igual al nombre de clase JVM de Pekko; (b) nueva convencion de claves
- **Recomendación:** (a) para compatibilidad de configuracion HOCON (Q-X-1). Consecuencias: claves de reason-overrides en config. Bloquea AC-CS-005 A3.
- **Filas afectadas:** AC-CS-005
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-CS-5 — exit-jvm / System.exit en Rust y terminacion del ActorSystem desde la fase final

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CoordinatedShutdown.scala:239-277; ActorSystem.scala:478-481,1086-1112 | Cierre 2026-10-31: Clasificacion: arquitectura (proceso vs JVM) con representacion que conserva claves. Resuelto por lectura: CoordinatedShutdown.scala:239-277 y ActorSystem.scala:474-482,1086-1112; CoordinatedShutdownSpec no prueba la salida del proceso.
- **Alternativas:** (a) `std::process::exit(code)` mantenido bajo el nombre de clave `exit-jvm`; (b) clave nueva `exit-process`
- **Recomendación:** (a) mantener claves; documentar que "jvm" significa proceso. Consecuencias: exit-jvm en Rust cierra el proceso. Bloquea AC-CS-006.1 A2/A3; AC-CS-006.2 puede avanzar.
- **Filas afectadas:** AC-CS-006.1;AC-CS-006.2
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-CS-6 — Hook de apagado del proceso: senales y registro en el runtime

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CoordinatedShutdown.scala:279-297,844-889; reference.conf:1268-1271 | Cierre 2026-10-31: Clasificacion: arquitectura (senales del proceso) + divergencia funcional (SIGINT). Resuelto por lectura: CoordinatedShutdown.scala:279-297,830-913 y reference.conf; CoordinatedShutdownSpec:584-659,757-803 prueba el recuento de hooks con un runtime simulado (JVMShutdownHooks) — el equivalente Rust debe abstraer el registro de hooks para poder probarlo igual.
- **Alternativas:** (a) tokio::signal (SIGTERM, y SIGINT como extension); (b) ctrlc/signal-hook; (c) solo API manual
- **Recomendación:** (a); SIGINT soportado es una diferencia observable respecto de Pekko (doc dice que SIGINT no funciona). Consecuencias: registro de hooks y ejecucion desde senal. Bloquea AC-CS-007.1/.2; el resto de CS no depende.
- **Filas afectadas:** AC-CS-007.1;AC-CS-007.2
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-CS-7 — Formato textual de Duration y colecciones en mensajes de log/error de CoordinatedShutdown y FSM

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CoordinatedShutdownSpec:402-440 afirma el warning "Coordinated shutdown phase [b] timed out after 100 milliseconds" (toString de FiniteDuration de Scala: "100 milliseconds"); FSMActorSpec:296 afirma "setting timer 't'/1500 milliseconds: Shutdown"; el cycle error incluye `Map(...)`/`Set(...)` de Scala (CoordinatedShutdown.scala:347-350,568); la variante CompletionStage de timeout usa Duration.toString de Java ("PT0.2S", PatternsTest.java:552-562).
- **Alternativas:** (a) implementar un Display de Duration con el formato de Scala ("100 milliseconds", "1 second", "1500 milliseconds"); (b) formato propio de Rust y adaptar los tests portados
- **Recomendación:** (a) para los textos que los specs afirman (timeouts de fase de CS, timers de FSM) mediante un unico Display compartido para Duration (tambien util a Q-FSM-3); el formato de colecciones del mensaje de ciclo y el ISO-8601 de la API Java quedan fuera de paridad (no afirmados). Consecuencias: tests portados de CS-004.2 y FSM-007 exigen el formato. Bloquea AC-CS-004.2 A1, AC-FSM-004/007 textos; puede avanzar todo lo demas.
- **Filas afectadas:** AC-CS-004.2;AC-CS-008;AC-FSM-004;AC-FSM-007;AC-ASK-008
- **Unidades afectadas:** CS
- **Origen:** classic-patterns

### Q-DSP-1 — Qué claves de executor se honran: fork-join, thread-pool, affinity-pool, virtual-thread

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** reference.conf:371-585; ForkJoinExecutorConfigurator.scala:43-49,105,120-234; ThreadPoolBuilder.scala:44-64,86-132,293-302; AffinityPool.scala:35-444; AbstractDispatcher.scala:370-465; VirtualizedExecutorService.scala:25-117
- **Alternativas:** (a) honrar todas las claves mapeándolas a un pool propio; (b) honrar parallelism-*, fixed-pool-size, thread-pool-*, affinity-*; mapear minimum-runnable, maximum-pool-size, virtualize a "aceptadas y validadas, con efecto documentado o sin efecto, con warning"; (c) pools propios independientes del runtime
- **Recomendación:** [Clasificación: arquitectura con exclusión parcial de efecto] (b) con equivalentes: fork-join -> pool work-stealing propio (FIFO por defecto; LIFO si se configura); thread-pool -> pool con cola acotada/no acotada y política "caller runs salvo apagado"; affinity-pool -> pool con cola acotada por worker y selector portado (sólo con hilos propios, Q-X-4 A); virtual-thread / virtualize -> tareas async (cumple la intención, sin nombres de hilo); `minimum-runnable` y `maximum-pool-size` se validan sin efecto (ver Q-DSP-6). Diferencias observables documentadas: nombres de hilo, compensación ante bloqueo, `atFullThrottle`. Sin exclusión: todas las claves se leen y validan. Bloquea la implementación de AC-DSP-008/009/013/014/019; puede avanzar: lectura/validación de claves y las funciones puras `scaledPoolSize` y `resolveMinimumRunnable`.
- **Filas afectadas:** AC-DSP-006,AC-DSP-008,AC-DSP-009,AC-DSP-010,AC-DSP-013,AC-DSP-014,AC-DSP-019
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DSP-2 — Registro de configuradores de dispatcher/executor/mailbox por FQCN (type, executor, mailbox-type)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Dispatchers.scala:197-300,381-407; AbstractDispatcher.scala:353-410; Mailboxes.scala:241-255; DispatchersSpec.scala:177-185; ActorSystemDispatcherSpec.scala:170-174
- **Alternativas:** (a) registro por nombre; (b) nombres FQCN literales de Pekko como claves alias
- **Recomendación:** [Clasificación: arquitectura; subordinada a Q-X-2] Ver Q-X-2; aceptar los nombres FQCN de Pekko como alias de los builtin (`Dispatcher`, `PinnedDispatcher`, `org.apache.pekko.dispatch.BalancingDispatcherConfigurator`, los cinco `executor`, los mailbox-type). Consecuencia: un nombre no registrado devuelve un error de configuración con el nombre. Bloquea sólo la carga por nombre (AC-DSP-004/010, AC-MBX-004); el registro programático puede avanzar.
- **Filas afectadas:** AC-DSP-004,AC-DSP-010,AC-MBX-004
- **Unidades afectadas:** DSP,MBX
- **Origen:** classic-dispatch

### Q-DSP-3 — ExecutionContext/Future helpers (AC-DSP-017): portar sólo parasitic o todo

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Future.scala:36-455 y CompletionStages.scala:28-220 (API Java sobre scala.concurrent.Future/CompletionStage); SameThreadExecutionContext (3 copias); SerializedSuspendableExecutionContext.scala:24-110; ExecutionContextSpec.scala:36-53,153-166,211-293; CompletionStagesTests.java; JavaFutureTests.java
- **Alternativas:** (a) portar `InlineExecutor` (parasitic) y `SerializedSuspendable`; excluir Futures/CompletionStages/japi; (b) sólo el trait Executor; (c) todo
- **Recomendación:** [Clasificación: exclusión de alcance (propuesta) para AC-DSP-017.2; el resto, necesario] (a): AC-DSP-017.1 (InlineExecutor) y AC-DSP-018 (SerializedSuspendable, utilidad interna con comportamiento afirmado) se portan; AC-DSP-017.2 (API Java de futuros: Futures, CompletionStages, japi) se documenta como equivalente `std::future`/`futures` sin API propia. La fila AC-DSP-017.2 sigue en alcance hasta autorización del Owner. Consecuencia: las pruebas Java (CompletionStagesTests, JavaFutureTests) no se portan. Bloquea sólo AC-DSP-017.2.
- **Filas afectadas:** AC-DSP-016.1,AC-DSP-017.1,AC-DSP-017.2,AC-DSP-018
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DSP-4 — Detección de ciclos de alias de dispatcher y profundidad máxima

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Dispatchers.scala:77-95 (getConfig: profundidad > 20 -> Config vacía), :157-161 (lookup: ConfigurationException tras 20 alias); ActorSystemDispatcherSpec.scala:170-174 (bucle de alias -> ConfigurationException); DispatchersSpec.scala:198-228
- **Alternativas:** (a) paridad con 20
- **Recomendación:** [RESUELTA POR LECTURA 2026-10-31; Clasificación: representación que conserva el contrato] (a) paridad con MaxDispatcherAliasDepth = 20 y los textos literales (AC-DSP-004, AC-DSP-022). No requiere decisión del Owner. No bloquea.
- **Filas afectadas:** AC-DSP-004,AC-DSP-022
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DSP-5 — throughput <=0: documentación (continúa hasta vaciar) vs código (equivale a 1)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Dispatcher.scala:37-40 (Scaladoc: "Zero or negative means the dispatcher always continues until the mailbox is empty"); Mailbox.scala:263-280 (`left = max(throughput,1)`, el bucle sólo continúa si `left > 1`); reference.conf:589-591; DispatcherActorSpec.scala:84-141 (sólo ejerce throughput 101 y 2)
- **Alternativas:** (a) seguir el código (0/neg = 1); (b) seguir la doc (0/neg = vaciar mailbox)
- **Recomendación:** [RESUELTA POR LECTURA 2026-10-31; Clasificación: representación que conserva el contrato] (a): el código es lo observable (throughput <= 0 equivale a 1 mensaje por turno) y ningún spec afirma (b); registrar la diferencia con el Scaladoc. No requiere decisión del Owner salvo que se desee seguir la documentación. No bloquea.
- **Filas afectadas:** AC-DSP-003,AC-MBX-002
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DSP-6 — minimum-runnable = -1 y valor por defecto efectivo en Rust (sin JDK)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ForkJoinExecutorConfigurator.scala:33-49 (resolveMinimumRunnable: configurado >= 0 verbatim; -1 con JDK >= 25 -> min(8, max(1, parallelism/2)); si no 1); reference.conf:491-507 (comentario dice "-1 (default)" pero la línea efectiva es `minimum-runnable = 1`); ForkJoinExecutorConfiguratorSpec.scala:76-121,145-175 (el caso "auto-scale the default on JDK 25+", :153-162, lee los defaults de reference.conf y espera >= 4: incoherente con el valor 1 efectivo; hoy `pending` en JDK < 25, no resoluble sin ejecutar con JDK 25)
- **Alternativas:** (a) default efectivo 1 y -1 equivale a 1 (comportamiento "JDK < 25"); (b) portar `resolveMinimumRunnable(configured, parallelism, jdk_major)` como función pura parametrizada y usar jdk_major = "legacy" en Rust; (c) aplicar siempre la política de JDK >= 25
- **Recomendación:** [Clasificación: divergencia funcional (no hay JDK en Rust)] (b): la función pura se porta y se prueba con el oráculo (A1-A6 de AC-DSP-008) y en tiempo de ejecución el valor efectivo por defecto es 1; -1 se comporta como en JDK < 25. Consecuencia observable: ninguna en Rust (el parámetro no tiene efecto con un pool propio salvo que se implemente compensación). No bloquea nada; la incoherencia de reference.conf/spec queda registrada como contradicción.
- **Filas afectadas:** AC-DSP-008,AC-DSP-019
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DSP-7 — BatchingExecutor y reenvío ante bloqueo (BlockContext) en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** BatchingExecutor.scala:23-147; AbstractDispatcher.scala:109,173-174 (resubmitOnBlock = true); ThreadPoolBuilder.scala:212-240 (PekkoForkJoinWorkerThread como BlockContext); ExecutionContextSpec.scala:55-208 (no-inline y serie, evitar inanición con Await/blocking, CallingThreadDispatcher como executor)
- **Alternativas:** (a) lote en thread_local como optimización + hook explícito `blocking(|| ..)` que reenvía el resto del lote (sin detección automática); (b) no portar el lote ni el reenvío; (c) lote sin reenvío y documentar que el código bloqueante debe ir a un dispatcher bloqueante
- **Recomendación:** [Clasificación: divergencia funcional] (a) mínimo: lote opcional con las garantías no-inline y ejecución en serie (A1 de AC-DSP-016.2) y un hook explícito de bloqueo; las pruebas A2-A4, A6, A7 de AC-DSP-016.2 (que dependen de `scala.concurrent.blocking`/`Await`) se adaptan al hook y se anotan como adaptadas. Consecuencia observable: no hay compensación automática de hilos bloqueados (ver Q-DSP-1). Bloquea la implementación de AC-DSP-016.2; no bloquea nada más.
- **Filas afectadas:** AC-DSP-016.2
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DSP-8 — Qué puede lanzar un executor del usuario cuando se migre el SPI ExecutorServiceConfigurator

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala:146-171 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-148 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:293-297 ; casos MBX-RS-01/02 de cases/oracle-only/mailbox.golden ; crates/rakka-actor/src/actor/cell.rs restart_survivor y system_dispatch
- **Alternativas:** (a) execute puede lanzar un Throwable, que el envío trata como hoy; un fallo ilegible (getMessage que lanza) no se expone / (b) además una forma pública de lanzarlo / (c) execute sólo puede rechazar, con exclusión explícita
- **Recomendación:** Sin decidir; (a) como base. Hoy el executor es interno y nada en Rakka produce un fallo ilegible: MBX-RS-02 queda pendiente. Con (a) no hay forma prevista de llegar al Error restarting <child> desde código de usuario, y en Pekko 2.0.0 sí la hay; tampoco es inalcanzable: el camino con un hijo muerto aún listado, sólo a través de la fuga de drop_guarded, ya se ejecuta con la carga patológica (caso fp-restart-survivor-send-fails y tests/classic_fault_propagation.rs); queda pendiente sólo el camino del executor (MBX-RS-02)
- **Filas afectadas:** AC-DSP-010 ; AC-CELL-007.3 ; AC-CELL-007.4
- **Unidades afectadas:** DSP ; CELL
- **Origen:** classic-dispatch

### Q-DSP-9 — Rechazo de registerForExecution dentro de MessageDispatcher.resume

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:326-332 ; actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala:146-171 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:64 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:490-580 ; Rakka crates/rakka-actor/src/actor/cell.rs Dispatcher::resume ; odd/tasks/mbx-001-dsp-023-dispatcher-suspend-resume.md (brecha conocida)
- **Alternativas:** (a) Dispatcher::resume conserva lo que hace hoy run_mailbox con la misma llamada: el Error del rechazo se publica y nada se propaga al llamador / (b) el rechazo se propaga desde resume hasta handleInvokeFailure, como en Pekko 2.0.0
- **Recomendación:** Sin decidir y sin recomendación en este registro: el Owner no aprobó el caso de oráculo MBX-DS-04 (D1, 2026-12-09). Según la revisión de slice 1 hoy no es observable: todo llamador de resume_after_failure (fault_resume, finish_create, finish_recreate) corre dentro de system_invoke con el mailbox Scheduled, set_as_scheduled falla y nada se envía ni se rechaza; un llamador nuevo fuera de un turno anula el argumento. No es una divergencia autorizada ni un camino declarado inalcanzable.
- **Filas afectadas:** AC-DSP-023 ; AC-MBX-001
- **Unidades afectadas:** DSP ; MBX
- **Origen:** classic-dispatch

### Q-DSP-12 — Trait ExecutionContext con exactamente execute y report_failure (traducción de scala.concurrent.ExecutionContext)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:139-142,208-224 ; actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:403-411
- **Alternativas:** (a) trait `ExecutionContext` con `execute` y `report_failure`; la struct actual pasa a ser la implementación del dispatcher y `ExecutionContext::parasitic` la segunda; sin runtime async (Q-X-4), pool ni motor de ejecución nuevos; el trait `Executor` del pool no se toca / (b) mantener la struct sin trait
- **Recomendación:** (a). No decide Q-SCH-5, Q-ASK-1, Q-CS-2 ni Q-DSP-3; los pools siguen en Q-DSP-1 (HOLD). Secuencia (T1 original): AC-DSP-016.1 y AC-DSP-017.1 primero, AC-DSP-018 después; las tres filas siguen afectadas y no se añade ninguna dependencia ni infraestructura de ejecución
- **Filas afectadas:** AC-DSP-016.1 ; AC-DSP-017.1 ; AC-DSP-018
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch

### Q-DW-1 — Igualdad del mensaje Terminated y existenceConfirmed para actores ya muertos

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:112-135 ; actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:717-724 ; actor/src/main/scala/org/apache/pekko/dispatch/Mailboxes.scala:54-72 ; actor-tests/src/test/scala/org/apache/pekko/actor/ActorSystemSpec.scala:370 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala:99-115 ; actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:76,87 ; actor-tests/src/test/scala/org/apache/pekko/actor/ActorSystemSpec.scala:253-264
- **Alternativas:** (a) PartialEq sólo por actor (como la case class de Pekko con segunda lista de parámetros) y existenceConfirmed=false al vigilar un actor ya muerto / (b) PartialEq por los tres campos / (c) por actor y existenceConfirmed
- **Recomendación:** (a): los specs hacen expectMsg(Terminated(a)(true,false)) y esperan igualdad por actor; documentar que existenceConfirmed no entra en equals [2026-10-31 cierre documental] Clasificación: representación que conserva el contrato. Resuelto leyendo: Terminated(actor)(existenceConfirmed, addressTerminated) compara y hashea sólo `actor` (case class con segunda lista de parámetros, Actor.scala:123-125); existenceConfirmed=false al vigilar un actor ya muerto porque su mailbox es el deadLetterMailbox (Mailboxes.scala:62-63 → DeadLetterActorRef.specialHandle, ActorRef.scala:717-724); es true cuando el Terminated llega por el camino normal (RoutingSpec.scala:76,87; ActorSystemSpec.scala:370). Consecuencia: `assert_eq!(Terminated{a,true,false}, Terminated{a,false,true})` debe cumplirse. Bloquea: `impl` de AC-DW-002/006 (PartialEq). Puede avanzar: el resto de DW.
- **Filas afectadas:** AC-DW-002 ; AC-DW-006
- **Unidades afectadas:** DW
- **Origen:** classic-cell

### Q-EVT-2 — Fidelidad byte a byte de la salida stdout de los loggers por defecto

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Logging.scala:993-1105 (formatos), Helpers.scala:108-113 (timestamp MM/dd/yyyy HH:mm:ss.SSS en zona del sistema), LoggerSpec.scala:319-345.
- **Alternativas:** (a) byte-compatible con Pekko (thread = nombre de hilo del runtime); (b) formato propio con `tracing`; (c) ambos: StandardOutLogger fiel y puente opcional a `tracing`
- **Recomendación:** [Clasificación: arquitectura (backend de logging)] (c), con (a) como default de DefaultLogger/StandardOutLogger. Consecuencias observables: formato byte a byte de stdout, hilo y marca de tiempo. Bloquea: AC-EVT-011/017 en su validación diferencial; el resto avanza.
- **Filas afectadas:** AC-EVT-011 ; AC-EVT-017 ; AC-EVT-020
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-4 — JavaLogger (java.util.logging) en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** JavaLogger.scala:32-120 (deprecado, JVM). Cierre 2026-10-31 (leídos JavaLogger.scala:29-121 y JavaLoggerSpec.scala:26-97): mapa de niveles Info->INFO, Debug->CONFIG, Warning->WARNING, Error->SEVERE, otros->FINE; los campos observables son nivel, mensaje, thrown, threadID, sourceClassName y sourceMethodName=null.
- **Alternativas:** (a) puente opcional a la fachada `log`; (b) sin equivalente (requiere exclusión explícita)
- **Recomendación:** [Clasificación: representación que conserva el contrato (con exclusión de los tipos JUL)] (a): puente opcional a la fachada `log` con un RecordingLogger de pruebas que captura nivel, mensaje, causa, hilo y clase origen; CONFIG pasa a Debug y FINE a Trace. Consecuencias observables: sin LogRecord.getMillis ni getSourceMethodName. Bloquea: nada; AC-EVT-021 avanza detrás de la feature `log-bridge`.
- **Filas afectadas:** AC-EVT-021
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-5 — API Java (EventBusJavaAPI, javadsl TestKit/EventFilter)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** event/japi/EventBusJavaAPI.scala; testkit javadsl/*. Cierre 2026-10-31: EventBusJavaAPI.scala son cuatro fachadas 1:1 sin lógica (delegan en traits Scala); javadsl.TestKit delega en TestProbe (TestKit.scala:56) y javadsl.EventFilter construye ErrorFilter/WarningFilter/InfoFilter/DebugFilter (EventFilter.scala:47-61); no hay specs ejecutables propios (TestKitApiTest sólo compila).
- **Alternativas:** (a) la misma API única en Rust (no existe distinción Java); (b) módulo de compatibilidad con nombres Java
- **Recomendación:** [Clasificación: representación que conserva el contrato] (a); la fila queda cubierta por AC-EVT-002..005 y AC-TK-001/005. Consecuencias observables: los nombres alternativos Java (getRef, expectMsgEquals, expectNoMsg) no existen salvo alias. Bloquea: nada.
- **Filas afectadas:** AC-EVT-022 ; AC-TK-011
- **Unidades afectadas:** EVT ; TK
- **Origen:** classic-system

### Q-EVT-6 — Asimetría de LogSource.fromAnyRef con sistema (getLogger vs Logging.apply)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Logging.scala:395-402: fromAnyRef(o, system) llama apply(c|a|s) sin sistema para Class/Actor/ActorRef/String, de modo que getLogger(system, "x") usa logSource "x" y Logging(system, "x") usa "x(pekko://sys)" (Logging.scala:318-322, 573-576, 679-682). Ningún spec afirma la diferencia.
- **Alternativas:** (a) replicar la asimetría; (b) unificar (siempre incluir la dirección); (c) unificar sin dirección
- **Recomendación:** [Clasificación: incertidumbre resuelta por lectura; replicar es sin coste] (a): conserva el comportamiento de Pekko; si el Owner prefiere unificar es una divergencia a registrar en `notes`. Consecuencias observables: sólo el texto de logSource de getLogger. Bloquea: nada.
- **Filas afectadas:** AC-EVT-013.3
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-7 — LoggingReceive exige is_defined_at antes de ejecutar el Receive

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** LoggingReceive.scala:87-105 registra en isDefinedAt (antes de apply) con el texto handled/unhandled; LoggingReceiveSpec.scala:96-128 afirma el orden Debug -> respuesta "x" y que un orElse que atiende antes el mensaje no registra.
- **Alternativas:** (a) Receive basado en tabla de casos tipados con `is_defined_at(&msg)` separado de `apply` (también útil para unhandled y become); (b) closures opacas y registrar tras ejecutar (rompe el orden observable); (c) macro `receive!` que genera ambos métodos
- **Recomendación:** [Clasificación: arquitectura (modelo de Receive de classic)] (a) o (c). Consecuencias observables: con (b) el Debug llega después de los efectos del handler. Bloquea: AC-EVT-019 (y el log de FSM con debug.fsm); relacionada con Q-X-3.
- **Filas afectadas:** AC-EVT-019
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-8 — Formato de la causa NoStackTrace en los loggers (stackTraceFor)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Logging.scala:1164-1174: para un NoStackTrace escribe " (clase: mensaje)" en lugar de la traza; Q-CELL-11 hace NoStackTrace a ActorKilledException y DeathPactException. Rakka no tiene formateador ni trazas de pila, pero sí una salida existente: crates/rakka-actor/src/event/mod.rs:167-172 (informe reentrante de un fallo de despacho) imprime `[ERROR] [src] message (causa)`; si el mensaje de la causa es nulo imprime `(clase)` donde Pekko imprime `(clase: null)`.
- **Alternativas:** (a) reproducir el sufijo al implementar AC-EVT-017; (b) excluirlo; (c) fijarlo junto con el formato de salida de Q-EVT-2
- **Recomendación:** [Clasificación: semántica observable (salida de logs)] (a). La diferencia queda trazada y no excluida (instrucción del Owner sobre Q-CELL-11, 2026-11-28). Bloquea: AC-EVT-017.
- **Filas afectadas:** AC-EVT-017
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-9 — Como un mensaje del usuario declara DeadLetterSuppression

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorRef.scala:566-573 (trait publico que el usuario extiende); ActorRef.scala:688-695; DeadLetterSupressionSpec.scala:33,89-93 (`case object SuppressedMsg extends DeadLetterSuppression`). En Rakka el mensaje es `Arc<dyn Any>` y no se puede preguntar si implementa un trait. Caso sdl-user-marker contra 2.0.0.
- **Alternativas:** (a) registro por tipo y sistema: `EventStream::suppress_dead_letters_of::<M>()`; (b) envoltorio publico alrededor del mensaje (el receptor veria el envoltorio); (c) trait con un envio propio (cambia el sobre y la SPI de colas); (d) registro global del proceso
- **Recomendación:** (a), implementada provisionalmente: la marca es por TypeId, vale por sistema y no se puede deshacer. Consecuencia: un sistema al que no se le declara el tipo publica DeadLetter donde Pekko publica SuppressedDeadLetter; un subtipo se declara uno por uno. Coherente con la recomendacion (a) de Q-CELL-12. Declarar SuppressedDeadLetter no se rechaza (documentado: con deadLetters suscrito a su canal publicaria sin fin). Bloquea el cierre de AC-REF-016 y AC-MBX-021.
- **Filas afectadas:** AC-REF-016;AC-MBX-021;AC-REF-015
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-10 — Texto (toString) de un mensaje de un tipo no conocido en los logs del runtime

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** event/Logging.scala:164-173 (Debug "unhandled message from <sender>: <msg>"); event/DeadLetterListener.scala:134-164. En Rakka el mensaje es `Arc<dyn Any>` (Q-X-3) y no tiene Display. Casos uf-* contra 2.0.0 (texto, entero y booleano).
- **Alternativas:** (a) registro por tipo y sistema de como se muestra un mensaje del usuario; (b) exigir Debug o Display al enviar; (c) texto fijo
- **Recomendación:** (a); hoy, sin registro, se imprime `<message without text>` para todo lo que no es texto, entero, booleano o caracter. Solo afecta al texto de logs.
- **Filas afectadas:** AC-EVT-010, AC-EVT-009
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EVT-12 — null de suscriptor y clasificador en EventStream/EventBus no aplicable (el modo `sys == null` queda pendiente del Owner)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/event/EventStream.scala:61,72,85 (IllegalArgumentException por null) ; actor/src/main/scala/org/apache/pekko/event/EventStream.scala:52,97-98,105-106,143-144,163-164 (`sys == null` es un modo funcional de compatibilidad: publish desuscribe un ref terminado, `startUnsubscriber()` devuelve Unit y no hace nada, :96-98; `initUnsubscriber` devuelve false, :104-106) ; actor/src/main/scala/org/apache/pekko/event/EventBus.scala:402-414 ; N-23, N-24 y N-25 son identificadores de la campaña T1 externa (NEW-A4-1): rakka-pending-2026-12-11/campaign-b/consolidation/divergences-T1.tsv:24-26, fuera del repositorio y no verificable desde él
- **Alternativas:** (a) no aplicable (sólo N-23 y N-25) con las tres condiciones de Q-REF-14/Q-REF-15/Q-CELL-15: los tipos (`&ActorRef`, clasificador no opcional) impiden el estado (sólo subscriber y classifier; N-24, el modo `sys == null`, NO se declara no aplicable: `EventStream::new()` de Rust no recibe sistema, crates/rakka-actor/src/event/mod.rs:149, y N-24 queda pendiente de decisión del Owner); una entrada por cláusula (N-23, N-25) en cases/not-applicable.tsv, cada una con su prueba de tipo / (b) modelar el null
- **Recomendación:** (a) sólo para subscriber y classifier null; sin recomendación para `sys == null` (pendiente del Owner)
- **Filas afectadas:** AC-EVT-005 ; AC-EVT-006
- **Unidades afectadas:** EVT
- **Origen:** classic-system

### Q-EXT-1 — Identidad del ExtensionId

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Extension.scala:123-124 (hashCode = identityHashCode, equals = eq, ambos final); ExtensionSpec.scala:43-53 (singletons).
- **Alternativas:** (a) `TypeId` del tipo que implementa ExtensionId (singleton por tipo); (b) dirección de un `static`; (c) clave explícita `&'static str`.
- **Recomendación:** (a) con una nota sobre extensiones parametrizadas. [Cierre documental 2026-10-31] Clasificación: representación (identidad del ExtensionId). Consecuencias observables: equals/hashCode por identidad (Extension.scala:123-124): dos instancias del mismo ExtensionId son extensiones distintas. Con TypeId esa propiedad desaparece para ExtensionIds del mismo tipo con distintos parámetros (nota). Bloquea: AC-EXT-001.1, AC-EXT-002 y, por el índice, AC-EXT-004; puede avanzar: AC-EXT-003.
- **Filas afectadas:** AC-EXT-001.1, AC-EXT-002
- **Unidades afectadas:** EXT
- **Origen:** classic-foundation

### Q-EXT-2 — Semántica de registerExtension: bloqueo, reentrada, caché de fallo

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorSystem.scala:1165-1221; ExtensionSpec.scala:82-97 (misma excepción en el 2.º intento, efectos laterales no revertidos); mensaje de timeout con `creation-timeout`.
- **Alternativas:** (a) mismo diseño con condvar y `creation-timeout`; (b) creación una sola vez con `OnceLock` y panic/Err cacheado; (c) async con `tokio::sync::OnceCell`.
- **Recomendación:** Depende de Q-X-4; (a) para runtime con hilos, (c) para async. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA (depende de Q-X-4). Consecuencias observables: reentrada, caché del fallo y mensaje de timeout con `creation-timeout`. Bloquea: AC-EXT-001.2; puede avanzar: AC-EXT-002.
- **Filas afectadas:** AC-EXT-001.2
- **Unidades afectadas:** EXT
- **Origen:** classic-foundation

### Q-EXT-3 — AC-EXT-004 como fila índice de extensiones provistas

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Las extensiones están en actor/CoordinatedShutdown.scala:42, serialization/SerializationExtension.scala:24, io/Tcp.scala:50, pattern/CircuitBreakersRegistry.scala:33, event/AddressTerminatedTopic.scala:38; cada una pertenece a otra unidad.
- **Alternativas:** (a) mantener la fila como índice y cerrarla cuando se cierren las filas hijas; (b) repartir cada extensión en su unidad.
- **Recomendación:** (a). [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA documental. Estado tras el cierre: AC-EXT-004 ya está extraída como índice de 11 extensiones con su fila dueña; la decisión sólo afecta a cómo se cierra la fila (índice con impl derivado de las hijas, recomendación (a)). Bloquea: el cierre de impl de AC-EXT-004; puede avanzar: todo lo demás.
- **Filas afectadas:** AC-EXT-004
- **Unidades afectadas:** EXT
- **Origen:** classic-foundation

### Q-FSM-1 — FSM en Rust: funciones parciales (when/whenUnhandled/transform), tipos S y D, respuestas y mensajes dinamicos

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** FSM.scala:439-441 (PartialFunction[Event, State]); 774-792 (orElse); 306-308 (replying Any) | Cierre 2026-10-31: Clasificacion: arquitectura (tipado) con representacion que conserva el contrato. Resuelto por lectura de FSM.scala y de todos los specs (FSMActorSpec, FSMTimingSpec, FSMTransitionSpec): todos los casos usan estados/datos como valores comparables por igualdad y mensajes `Any`; requiere `S: Eq+Hash` (stateFunctions es un mutable.Map[S, ...]).
- **Alternativas:** (a) trait Fsm con tablas de closures Option-returning y `Box<dyn Any>` para mensajes (Q-X-3); (b) enum cerrado de eventos por FSM (solo tipado)
- **Recomendación:** (a) para paridad con classic; (b) corresponde a Typed (Q-X-8). Consecuencias: forma de la API publica del trait Fsm. Bloquea el diseno de AC-FSM-001.1/.2, 002, 008, 009; la logica de State inmutable y de timers puede prototiparse sin ella.
- **Filas afectadas:** AC-FSM-001.1;AC-FSM-001.2;AC-FSM-002;AC-FSM-008;AC-FSM-009
- **Unidades afectadas:** FSM
- **Origen:** classic-patterns

### Q-FSM-2 — Timers de FSM y state timeout: sobre el scheduler y generacion de cancelacion

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** FSM.scala:105-160,814-829,896-907 | Cierre 2026-10-31: Clasificacion: arquitectura (scheduler) con representacion que conserva el contrato. Resuelto por lectura: FSM.scala:97-155,814-829,896-907 (generacion Int/Long, TimeoutMarker, Timer con owner).
- **Alternativas:** (a) replicar generacion (TimeoutMarker/Timer con gen) sobre el scheduler de AC-SCH; (b) timers locales de tokio
- **Recomendación:** (a) (paridad de cancelacion de mensajes ya encolados); depende de Q-X-4. Consecuencias: semantica "at most once tras cancelar" (FSMTimingSpec:100-127). Bloquea AC-FSM-003 y AC-FSM-004; no bloquea el resto de FSM.
- **Filas afectadas:** AC-FSM-003;AC-FSM-004
- **Unidades afectadas:** FSM
- **Origen:** classic-patterns

### Q-FSM-3 — Textos de log exactos de FSM y debug.fsm

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** FSM.scala:616-617,631-632,787-790,981-1004 ; FSMActorSpec:262-312 | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (textos de log). Resuelto por lectura: FSMActorSpec:262-312 fija los textos "setting timer 't'/1500 milliseconds: Shutdown", "transition 1 -> 2", "canceling timer 't'" y los prefijos "processing Event(go,null) from Actor[" (nota: el formato de Duration es el toString de Scala, ver Q-CS-7).
- **Alternativas:** (a) emitir exactamente los textos de Pekko por el logging de rakka (Q-X-7); (b) estructurar los campos
- **Recomendación:** (a): son aserciones de spec (prefijos y textos completos en :296,:297,:304). Consecuencias: solo logs de depuracion y warning "unhandled event ..."; bloquea AC-FSM-005, AC-FSM-007 A1/A3; el log rotativo (getLog) puede avanzar.
- **Filas afectadas:** AC-FSM-005;AC-FSM-007
- **Unidades afectadas:** FSM
- **Origen:** classic-patterns

### Q-IO-1 — Modelo de ejecución de pekko.io: selectores + pinned-dispatcher + actores de canal vs tokio/mio con actores-conexión

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** SelectionHandler.scala:84-387 (bucle select, interest ops); reference.conf:930-1138 (nr-of-selectors, selector-dispatcher, worker-dispatcher, select-timeout); TcpConnectionSpec.scala:883-1142 (ChannelRegistry simulado); Q-X-4
- **Alternativas:** (a) Reproducir selectores sobre mio con un hilo por selector y actores de canal que reciben ChannelReadable/Writable; (b) actores-conexión sobre tokio TcpStream/UdpSocket manteniendo el protocolo de mensajes público y descartando interest ops; (c) híbrido: costura ChannelRegistry para portar los specs de conexión y tokio detrás
- **Recomendación:** (c): protocolo público idéntico (Bind/Connect/Register/Write...), costura `ChannelRegistry` interna para poder portar TcpConnectionSpec/TcpListenerSpec (Q-IO-2), y claves nr-of-selectors/selector-dispatcher/worker-dispatcher/select-timeout aceptadas con efecto documentado (probable no-op). Depende de Q-X-4 | Clasificación (cierre documental 2026-10-31): arquitectura.
- **Filas afectadas:** AC-IO-001; AC-IO-002.2; AC-IO-002.3; AC-IO-002.4; AC-IO-002.7; AC-IO-003; AC-IO-004.1; AC-IO-004.2; AC-IO-004.4; AC-IO-006.1; AC-IO-006.2; AC-IO-007; AC-IO-008.5; AC-IO-011
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser

### Q-IO-2 — Estrategia de port de specs de conexión que simulan el selector

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TcpConnectionSpec.scala:96-1142 (36 tests con selector.send(ChannelReadable/Connectable)); TcpListenerSpec.scala:36-142; TcpIntegrationSpec.scala:41-205 (caja negra)
- **Alternativas:** (a) Portar solo los specs de integración (caja negra); (b) portar también los de conexión sobre un ChannelRegistry falso inyectable; (c) reescribir los de conexión como integración en loopback
- **Recomendación:** (b) si Q-IO-1 adopta la costura ChannelRegistry; si no, (c) manteniendo las aserciones de secuencia de mensajes. Los tests pending/ignore (TcpConnectionSpec.scala:109,316-320) no son aserciones | Clasificación (cierre documental 2026-10-31): arquitectura (estrategia de validación, no de comportamiento).
- **Filas afectadas:** AC-IO-002.2; AC-IO-002.3; AC-IO-002.4; AC-IO-002.5; AC-IO-002.6; AC-IO-004.4
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser

### Q-IO-3 — Piezas NIO/JVM/SO específicas: buffers directos y limpieza, workaround de Windows, finish-connect-retries, transferTo, DatagramChannelCreator, textos de error del SO

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** DirectByteBufferPool.scala:38-106; ByteBufferCleaner.java:21-100; reference.conf:964-1025; TcpConnection.scala:224-250,533-549; Inet.scala:86-101; TcpConnectionSpec.scala:97-98 (mensajes por plataforma)
- **Alternativas:** (a) Portar todo con equivalentes (pool de BytesMut, socket2, sendfile, factoría de sockets); (b) aceptar las claves y no implementar ByteBufferCleaner, windows-workaround, finish-connect-retries; (c) excluir WritePath/WriteFile
- **Recomendación:** (a) para pool de buffers, opciones de socket (socket2), WritePath (tokio::fs + sendfile) y DatagramSocketFactory; (b) para ByteBufferCleaner (Drop), windows-connection-abort-workaround y finish-connect-retries, cuya exclusión se propone al Owner; el texto de ErrorClosed/CommandFailed.cause será el del SO (std::io::Error) y los tests lo comparan contra constantes por plataforma como hace Pekko | Clasificación (cierre documental 2026-10-31): exclusión de alcance parcial y representación.
- **Filas afectadas:** AC-IO-002.1; AC-IO-002.3; AC-IO-002.5; AC-IO-002.6; AC-IO-003; AC-IO-005; AC-IO-006.3; AC-IO-010; AC-IO-013
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser

### Q-IO-4 — Resolver inet-address: caché y propiedades JVM, preferencia IPv6, API deprecada y clave de caché Ip()

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** InetAddressDnsResolver.scala:49-174; InetAddressDnsResolverSpec.scala:31-149; Dns.scala:76-160,257-267 (preferIPv6Addresses); SimpleDnsCacheSpec.scala:77 (TODO)
- **Alternativas:** (a) "default" = 30 s positivo / Never negativo, sin propiedades de entorno, IPv4 primero; (b) leer variables de entorno análogas; (c) portar también la API deprecada Dns.Resolve/Resolved y reproducir la clave de caché Ip() inconsistente
- **Recomendación:** (a) para TTL y IPv6 (las propiedades networkaddress.cache.* y java.net.preferIPv6Addresses no existen); no portar la API deprecada salvo que el Owner la pida; la clave Ip() inconsistente se corrige (clave por flags reales) y se anota la diferencia | Clasificación (cierre documental 2026-10-31): divergencia funcional (propiedades JVM inexistentes en Rust).
- **Filas afectadas:** AC-IO-002.3; AC-IO-008.1; AC-IO-008.3; AC-IO-009.8
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser

### Q-IO-5 — Nombres de host en UDP y UdpConnected: Send con miss de caché y doConnect que ignora la dirección resuelta

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** WithUdpSend.scala:58-78 (miss -> CommandFailed inmediato); UdpConnection.scala:55-63,82-92 (doConnect(address) usa remoteAddress); UdpIntegrationSpec.scala:62-73; UdpConnectedIntegrationSpec.scala:61-77; MEDIDO 2026-10-31 con el jar 1.7.1 (ORACLE=jars, jshell local): UdpConnected.Connect a InetSocketAddress.createUnresolved("localhost",40999) -> CommandFailed; a una dirección ya resuelta -> Connected; a "doesnotexist.local" -> CommandFailed. UdpConnection.scala:88 channel.connect(remoteAddress) usa la dirección sin resolver.
- **Alternativas:** (a) Replicar exactamente (UdpConnected a host por nombre siempre falla; el primer Send a nombre falla); (b) corregir: conectar a la dirección resuelta y esperar la resolución en Send; (c) corregir solo UdpConnected
- **Recomendación:** (b) con diferencia documentada: es un defecto de 1.7.1 CONFIRMADO con el jar (ya no hace falta correr más oráculo). Consecuencia observable: Connect por nombre siempre falla en Pekko; si se corrige, un programa que dependía del CommandFailed pasa a conectar. Qué bloquea: sólo el cierre de impl de AC-IO-007 (Connect por nombre) y AC-IO-006.2 (Send con nombre); puede avanzar el resto de UDP | Clasificación (cierre documental 2026-10-31): incertidumbre RESUELTA por medición; queda una divergencia funcional (corregir un defecto de 1.7.1) que sólo decide el Owner.
- **Filas afectadas:** AC-IO-006.2; AC-IO-007
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser

### Q-IO-6 — Nameservers por defecto del async-dns y alcance de /etc/resolv.conf

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** DnsSettings.scala:62-80,110-127,195-253 (JNDI y sun.net.dns.ResolverConfiguration); ResolvConfParser.scala:42-76 (solo search/domain/ndots); DnsSettingsSpec.scala:42-48 (solo "no lanza")
- **Alternativas:** (a) Leer líneas nameserver de /etc/resolv.conf (Unix) y APIs del SO en Windows/macOS; (b) exigir nameservers explícitos (error IllegalState con el mismo texto); (c) crate externo (hickory/resolv-conf)
- **Recomendación:** (a) en Unix con (b) como error cuando la lista queda vacía, con el mismo texto de IllegalStateException; Windows/macOS: pendiente de decisión del Owner. Pekko no lee "nameserver" del archivo, por lo que es una ampliación observable | Clasificación (cierre documental 2026-10-31): divergencia funcional (ampliación observable: leer nameserver de /etc/resolv.conf).
- **Filas afectadas:** AC-IO-009.1; AC-IO-009.2; AC-IO-009.6
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser

### Q-JAPI-1 — Superficie Java-facing (AbstractActor y familia, AbstractFSM, japi.function, EventBus Java, sobrecargas, fábricas IO, Props.create con Creator/lambda)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** AbstractActor.scala:32-427; AbstractFSM.scala:26-586; AbstractProps.scala:28-138; EventBusJavaAPI.scala:26-230; JavaAPI.java:66-161; Tcp.scala:702-; Udp.scala:257-363; FACHADA DEMOSTRADA: ActorCell implementa AbstractActor.ActorContext (ActorCell.scala:426) y getContext es un cast (AbstractActor.scala:236); AbstractFSM reenvía a FSM (AbstractFSM.scala:86-204); EventBusJavaAPI contiene un bus Scala anónimo y reenvía 1:1 (EventBusJavaAPI.scala:57-230); TcpMessage/UdpMessage/UdpConnectedMessage construyen case classes (Tcp.scala:702-933); sobrecargas Duration/Optional/CompletionStage convierten y delegan (AC-JAPI-008). COMPORTAMIENTO DIFERENCIAL propio: ReceiveBuilder (AC-JAPI-012), Match/PFBuilder (AC-JAPI-004.x), builders FSM (AC-JAPI-003), validaciones de Props.create (ActorCreationTest.java:186-341, AC-JAPI-006), JavaPartialFunction (AC-JAPI-013), japi.Option (AC-JAPI-005.1), getReceiveTimeout (AC-JAPI-001). Deprecaciones: FI.* y japi.{Function,Procedure,Effect,Predicate,Creator,Option} deprecadas, retiro anunciado en Pekko 2.0.0 (FI.java:28-36, JavaAPI.scala:34-35,200); TypedActor deprecado desde Akka 2.6.0. Los únicos tests de EventBus Java y fábricas IO viven en el módulo docs
- **Alternativas:** (a) Excluir la superficie Java (la API Rust es una sola) manteniendo en alcance el comportamiento observable; (b) reproducir clases base con traits y builders; (c) portar solo las validaciones de Props
- **Recomendación:** (a) propuesta de exclusión de los nombres/clases Java; las filas siguen en alcance con impl=pending y su semántica queda cubierta por las filas Scala/Rust equivalentes (CELL, FSM, EVT, SCH, IO). Si el Owner no autoriza la exclusión se implementa (b) | Clasificación (cierre documental 2026-10-31): exclusión de alcance (superficie Java duplicada). | Consecuencias observables: sin fachada ningún programa Rust observa diferencia en el comportamiento de actores, FSM, buses, IO, scheduler; sólo desaparecen nombres Java (getX, Optional, CompletionStage). Qué bloquea: cierre de impl de las 13 filas JAPI; no bloquea ninguna fila CELL/FSM/EVT/IO/SCH. Qué avanza: todo el resto; si se acepta (a), las filas JAPI se cierran por equivalencia con evidencia de fachada y se conservan sólo los comportamientos diferenciales listados (ver Q-JAPI-2 y Q-JAPI-4).
- **Filas afectadas:** AC-JAPI-001; AC-JAPI-002; AC-JAPI-003; AC-JAPI-004.3; AC-JAPI-005.1; AC-JAPI-005.2; AC-JAPI-005.4; AC-JAPI-006; AC-JAPI-007; AC-JAPI-008; AC-JAPI-010; AC-JAPI-011; AC-JAPI-013
- **Unidades afectadas:** JAPI
- **Origen:** classic-io-ser

### Q-JAPI-2 — ReceiveBuilder/PFBuilder/Match para receive dinámico: igualdad de tipo exacto vs isInstance

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** PFBuilder.java:43-148; Match.java:131-133; MatchBuilderTest.java:28-58 (Integer antes que Number); Q-X-3, Q-X-6; ReceiveBuilderTest.java:89-287 (A1-A11: orden de alta, isInstance con interfaz Msg, matchEquals por equals, matchUnchecked con ClassCastException); PFBuilder.build() resetea y ReceiveBuilder.build() no (medido con el jar 1.7.1)
- **Alternativas:** (a) Builder por TypeId exacto con match_any/match_equals y MatchError como Err; (b) emular isInstance con la relación de supertipos de Q-X-6; (c) no ofrecer builder (solo match de Rust)
- **Recomendación:** (a) como utilidad idiomática de los actores classic con Box<dyn Any> (Q-X-3), con (b) si Q-X-6 define supertipos; la diferencia con isInstance se documenta | Clasificación (cierre documental 2026-10-31): divergencia funcional (isInstance vs TypeId exacto). | Consecuencias observables: con TypeId exacto un caso por trait/interfaz no atrapa implementadores (ReceiveBuilderTest.java:108-121 no portable literalmente); con supertipos declarados (Q-X-6) sí. Qué bloquea: la fila AC-JAPI-012 y los builders de AC-JAPI-003/004.x; qué avanza: el resto.
- **Filas afectadas:** AC-JAPI-003; AC-JAPI-004.1; AC-JAPI-004.2; AC-JAPI-004.4; AC-JAPI-012
- **Unidades afectadas:** JAPI
- **Origen:** classic-io-ser

### Q-JAPI-3 — TypedActor clásico deprecado (proxies JDK dinámicos)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TypedActor.scala:43-524; TypedActorSpec.scala:290-588; Akka 2.6 deprecación (@deprecated); TypedActorFactory.typedActorOf aplica el dispatcher de TypedProps (medido con el jar 1.7.1: withDispatcher("my-disp") ejecuta el método en el hilo my-disp); DefaultReturnTimeout=5000 ms (pekko.actor.typed.timeout, reference.conf:147-152)
- **Alternativas:** (a) Excluir; (b) macro `#[typed_actor]` que genere un proxy desde un trait con las cuatro formas de retorno; (c) portar solo MethodCall y el actor interno sin proxy
- **Recomendación:** (a) exclusión propuesta (deprecado y sin equivalente dinámico); la fila sigue en alcance. Si el Owner prefiere paridad, (b) con la semántica de invoke de TypedActor.scala:466-499 (void unidireccional, Future sin bloqueo, Option con timeout -> none, valor con Await) | Clasificación (cierre documental 2026-10-31): exclusión de alcance (API deprecada). | Consecuencias observables: sin portar, ningún programa Rust puede llamar a un actor como si fuera un objeto con interfaz; la alternativa nativa es el enum de mensajes + ask. Qué bloquea: AC-JAPI-009.1-.3; nada más depende de TypedActor.
- **Filas afectadas:** AC-JAPI-009.1; AC-JAPI-009.2; AC-JAPI-009.3
- **Unidades afectadas:** JAPI
- **Origen:** classic-io-ser

### Q-JAPI-4 — Divergencias de la fachada Java si se porta: quirks no replicados

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** AbstractActor.getReceiveTimeout() sin timeout lanza IllegalArgumentException("toNanos not allowed on infinite Durations") (medido con el jar 1.7.1; AbstractActor.scala:168-171); ReceiveBuilder.build() no resetea pese al Javadoc (ReceiveBuilder.java:57-69; medido); UdpConnectedMessage.connect(..., null, ...) produce Some(null) mientras TcpMessage.connect usa Option(null) (UdpConnected.scala:208 vs Tcp.scala:724); matchEquals(null) lanza NullPointerException al evaluar (medido); Duration de Java que no cabe en nanos de Long lanza ArithmeticException (medido)
- **Alternativas:** (a) No replicar: getReceiveTimeout devuelve Option, build consume el builder, local_address es Option, matchEquals valida al registrar; (b) replicar cada quirk con su excepción; (c) no portar la fachada (Q-JAPI-1 a) y descartar la pregunta
- **Recomendación:** (a) si se porta la fachada; (c) si se acepta Q-JAPI-1 (a). Consecuencias observables: sólo para programas que dependieran de la excepción o de la reutilización del builder; en ambos casos son defectos/artefactos de la fachada Java, no contrato de actores. Qué bloquea: la implementación de AC-JAPI-001 (getReceiveTimeout), AC-JAPI-012 (build) y AC-JAPI-010 (UdpConnectedMessage.connect) sólo si Q-JAPI-1 elige portar. Clasificación: divergencia funcional condicionada a Q-JAPI-1
- **Filas afectadas:** AC-JAPI-001; AC-JAPI-008; AC-JAPI-010; AC-JAPI-012
- **Unidades afectadas:** JAPI
- **Origen:** classic-io-ser

### Q-MBX-1 — Semántica de BoundedMailbox: enqueue bloqueante con push-timeout vs. no bloqueante

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Mailbox.scala:557-571 (BoundedQueueBasedMessageQueue: offer con timeout si pushTimeOut>=0, put si <0, DeadLetter si vence); :604-629 (deque acotado, igual con offerFirst/putFirst); :1000-1033 (BoundedControlAwareMailbox: awaitNanos, timeout <=0 descarta de inmediato); util/BoundedBlockingQueue.scala:99-113; reference.conf:644-647; Mailboxes.scala:257-266 (warning por pushTimeOut no cero; Pekko recomienda 0); MailboxConfigSpec.scala:56-92 (DeadLetter con capacidad llena; timeouts -1/0/100 ms); ActorWithBoundedStashSpec.scala:119-133 (offerFirst con 500 ms).
- **Alternativas:** (a) `tell` síncrono que bloquea el hilo emisor hasta pushTimeOut (paridad); (b) `tell` nunca bloquea: si está lleno, DeadLetter inmediato (equivale a push-timeout=0); (c) paridad en el modo 0 y `try_tell`/`tell_async` awaitable para timeout>0, con `tell` bloqueante sólo fuera de un worker async
- **Recomendación:** [Clasificación: divergencia funcional condicionada por Q-X-4] Implementar (c): `mailbox-push-timeout-time=0` y timeouts >0 en cola con envío awaitable; `tell` sincrónico con timeout>0 bloquea el hilo (paridad) sólo fuera de un worker async; diferencia observable documentada. Consecuencias observables: con la cola llena y timeout>0 el emisor ve una latencia de hasta pushTimeOut y luego un DeadLetter; con 0 el descarte es inmediato; con <0 espera sin límite (riesgo de interbloqueo, como en Pekko); BoundedControlAwareMailbox con timeout <=0 descarta de inmediato. Bloquea la implementación de: AC-MBX-007 y las variantes acotadas de AC-MBX-009/010/011/012 con timeout>0 y AC-MBX-016 (overflow del stash en deque acotado). Puede avanzar: todas las colas no acotadas, NonBlockingBoundedMailbox (AC-MBX-008) y las acotadas con timeout 0. Requiere decisión del Owner (Q-X-4).
- **Filas afectadas:** AC-MBX-007,AC-MBX-016
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-2 — Identidad de tipo de cola / semántica: reflexión de marker traits vs. descriptor explícito

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Mailboxes.scala:112-152 (Reflect.findMarker sobre RequiresMessageQueue[T] y ProducesMessageQueue[T]); Mailbox.scala:509-629,873-899; ActorMailboxSpec.scala:202-251 (listas de semánticas esperadas con isInstance) y :224-234,453-458 (un marcador DEFINIDO POR EL USUARIO, MCBoundedMessageQueueSemantics, mapeado vía pekko.actor.mailbox.requirements)
- **Alternativas:** (a) `enum/bitflags QueueSemantics` cerrado declarado por MailboxType y por el actor; (b) TypeId + subtyping manual; (a') conjunto ABIERTO de semánticas (nombre/TypeId registrado) con tabla de implicancia extensible
- **Recomendación:** [Clasificación: representación que conserva el contrato] (a'): un conjunto abierto de semánticas con implicancia codificada (UnboundedDequeBased implica Deque, Unbounded y MultipleConsumer; BoundedDequeBased implica Deque, Bounded y MultipleConsumer; ControlAware(Un)Bounded implican ControlAware, (Un)Bounded y MultipleConsumer; Logger implica Unbounded) y mapeo `requirements` por nombre de semántica. Un enum cerrado NO basta: el spec usa un marcador de usuario (MCBoundedMessageQueueSemantics, ActorMailboxSpec.scala:224-234). Consecuencia: desbloquea AC-MBX-013/014/015/018 sin afectar a las colas. No bloquea a otras filas.
- **Filas afectadas:** AC-MBX-013,AC-MBX-014,AC-MBX-015
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-3 — ControlMessage: detección de mensajes de control en mensajes `dyn Any`

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Mailbox.scala:877-880,957-960 (match por tipo dinámico `Envelope(_: ControlMessage, _)`); ControlAwareDispatcherSpec.scala:30,48-72 (`case object ImportantMessage extends ControlMessage`)
- **Alternativas:** (a) trait/método opcional en el envoltorio Envelope; (b) registro de TypeId de control; (c) predicado en el MailboxType
- **Recomendación:** [Clasificación: representación; depende de Q-X-3] (b) registro por TypeId a nivel sistema + hook (c) predicado en el MailboxType para colas custom. Consecuencia observable: sólo los mensajes registrados se tratan como control (orden: control primero, FIFO por clase). Bloquea la implementación de AC-MBX-012 (ambas variantes); el resto puede avanzar.
- **Filas afectadas:** AC-MBX-012
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-4 — Comparator de prioridad sobre Envelope: orden estable bajo empate para UnboundedPriorityMailbox

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Mailbox.scala:741-745,789-793 (PriorityBlockingQueue sin garantía entre iguales; StablePriorityBlockingQueue con número de secuencia); util/StablePriorityQueue.scala:14-87; PriorityDispatcherSpec.scala:58-98 (prioridades DISTINTAS: no ejerce empates); StablePriorityDispatcherSpec.scala:100-104 (afirma FIFO entre iguales)
- **Alternativas:** (a) usar siempre heap estable también en el no estable (más estricto que Pekko); (b) BinaryHeap sin secuencia
- **Recomendación:** [RESUELTA POR LECTURA 2026-10-31; Clasificación: representación que conserva el contrato] El spec del mailbox no estable nunca ejerce empates y la implementación no los especifica, de modo que Rust no debe afirmar ningún orden entre iguales (b: BinaryHeap sin secuencia); el estable sí lleva secuencia (FIFO afirmado). No requiere decisión del Owner salvo que se quiera endurecer el contrato (a, rechazado por diferir sólo hacia más estricto). No bloquea nada.
- **Filas afectadas:** AC-MBX-009,AC-MBX-010
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-7 — PriorityGenerator.compare: resta de Int con desbordamiento

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Dispatcher.scala:181-182 (`compare = gen(a.message) - gen(b.message)` con Int de complemento a dos); Mailbox.scala:732-822 (todas las colas de prioridad usan ese comparador); PriorityDispatcherSpec.scala:38-50 y StablePriorityDispatcherSpec.scala:37-51 (prioridades acotadas, no ejercen el desborde)
- **Alternativas:** (a) paridad: `gen(a).wrapping_sub(gen(b))`; (b) `i32::cmp` (corrige el desborde pero invierte el orden cuando |a-b| > 2^31-1); (c) restar en i64
- **Recomendación:** [Clasificación: divergencia funcional menor] (a) paridad con el desborde envolvente y documentarlo; un usuario que necesite prioridades extremas debe usar un comparador propio. Consecuencia observable: con prioridades como Int.MinValue frente a Int.MaxValue el orden es el de Pekko (incorrecto). Si el Owner prefiere (b) se anota Q: en la columna notes. Bloquea sólo el cierre de AC-MBX-009/010 en el borde; el resto puede avanzar.
- **Filas afectadas:** AC-MBX-009,AC-MBX-010
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-11 — Creación asíncrona de actores (RepointableActorRef) y rechazo del executor en Dispatcher.attach

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Oráculo MBX-RJ-05 (Pekko 2.0.0, JDK 17, 5 ejecuciones idénticas): con un executor que rechaza dos veces, `actorOf` DEVUELVE el ref, se publica un solo `Error` (`registerForExecution was rejected twice!`), el supervisor falla y se reinicia (su hermano termina) y el actor nuevo queda sin arrancar ni terminar. Fuentes: AbstractDispatcher.scala:196-199 (attach), RepointableActorRef.scala:95-135 (initialize/point), Children.scala:279-345 (makeChild: sólo la ruta síncrona `async=false` hace `unreserveChild` y relanza al que llama).
- **Alternativas:** (a) mantener la creación síncrona del piloto como estado definitivo (equivale a `async=false` de Pekko, que sólo usan guardianes y proveedor); (b) implementar el protocolo asíncrono (`Supervise(async=true)` procesado por el supervisor con `RepointableActorRef` y `UnstartedCell`): cambia el momento de arranque de TODOS los actores y exige revalidar el corpus completo; (c) (a) más un fallo del supervisor sólo ante rechazo, sin celda sin iniciar
- **Recomendación:** (b) como destino de paridad (criterio del Owner, 2026-11-21: la creación asíncrona de hijos, la supervisión y la propagación de fallos son contratos pendientes; la creación síncrona actual es un estado TRANSITORIO explícito, no una desviación aceptada). División vertical: A) `RepointableActorRef` y `UnstartedCell` como tipos propios, sin conectar a `actor_of` (cola de usuario y de sistema, instalación de la celda real con los mensajes de sistema primero y los de usuario en orden; oráculo MBX-UC-01..04); B) conectar `attach_child` con `Supervise(async=true)` SÓLO en la ruta de `system.actorOf`/`attachChild` (en Pekko `context.actorOf` es síncrono: `makeChild(async = false)`, un `LocalActorRef` ya adjunto), con la suspensión heredada en ambas (arranque dentro del turno del padre, hijo que hereda la suspensión del padre; cambia el momento de arranque de todos los actores: revalida el corpus de 2960 casos, los 407 escenarios y los fuzzers de jerarquía/tell/escenarios); C) rutas de fallo: `catchFailures`/`initWithFailure` y el rechazo en `attach` (MBX-RJ-05: falla el supervisor y el actor nuevo no arranca). Consecuencias observables: sólo el momento de arranque, el orden de los mensajes previos al arranque y los fallos de creación; nada de PR 6 queda bloqueado. Registro de la respuesta pendiente en docs/decisions/owner-decisions.tsv (sólo lo edita el Owner).
- **Filas afectadas:** AC-DSP-002,AC-CELL-003,AC-MBX-002
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-18 — Política de rendimiento del ping-pong tras corregir la contención del `ThreadPool`

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** MailboxConfigSpec.scala:322-329 (Pekko 2.0.0) ; docs/evidence/dispatcher-queue-contention.md
- **Alternativas:** (a) mantener el `within(30.seconds)` original en el gate habitual (opción (b) de Q-MBX-16), nunca en QoS background, más mediciones antes/después en los cambios de `dispatch/` o de la planificación de la celda, en MILESTONE y antes de un release; (b) dejar los 30 s fuera del gate y sólo como medición con esa política
- **Recomendación:** (a) propuesta, sin aplicar. Una medición fallida bloquea que el PR salga de borrador o se fusione, que el MILESTONE pase y que se publique el release, hasta corregirlo o una decisión del Owner; no se reintenta hasta que pase. El máximo observado fuera de QoS background (7,89 s; 12,92 s en QoS background sin quemadores y con carga baja) es de una sola máquina; no se midió con builds concurrentes, en Linux ni con pocos núcleos, y con QoS background y CPU sobresuscrita el límite falla antes y después
- **Filas afectadas:** AC-MBX-006
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-19 — Visibilidad del mensaje de capacidad negativa a nivel de cola (`BoundedNodeMessageQueue`)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/java/org/apache/pekko/dispatch/AbstractBoundedNodeQueue.java ; actor/src/main/scala/org/apache/pekko/dispatch/Mailbox.scala:435-466,707-724 ; crates/rakka-actor/src/dispatch/bounded_node_queue.rs
- **Alternativas:** (a) hacer pública la cola `BoundedNodeMessageQueue` con un constructor que rechace la capacidad negativa con "AbstractBoundedNodeQueue.capacity must be >= 0"; (b) mantener la cola privada y aceptar que sólo se observa el mensaje de `NonBlockingBoundedMailbox` (exclusión de ese mensaje en AC-MBX-008)
- **Recomendación:** (a) propuesta, sin implementar. En Pekko la clase es pública y quien la construye directamente recibe ese mensaje; en Rakka no se puede construir. AC-MBX-008 sigue partial hasta la decisión
- **Filas afectadas:** AC-MBX-008
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-MBX-20 — Una clase de pekko.actor.mailbox.requirements propia de la aplicacion no se puede comprobar

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/Mailboxes.scala:76-98 ; crates/rakka-actor/src/dispatch/configured.rs (check_requirement_table)
- **Alternativas:** (a) rechazar solo lo que se sabe que no existe (nombres org.apache.pekko. desconocidos y claves sin comillas) y aceptar los demas; (b) rechazar todo nombre desconocido; (c) registro de semanticas dado al crear el sistema
- **Recomendación:** [Clasificacion: comportamiento observable] (a), implementada provisionalmente. Con (a) un nombre de aplicacion mal escrito arranca el sistema donde Pekko lanza ConfigurationException; (b) impide configurar semanticas propias. No cierra filas.
- **Filas afectadas:** AC-MBX-014
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch

### Q-REF-1 — Representación de "sin sender" y valor de sender() fuera de un mensaje

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:416 ; actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:44-52 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:596-600 ; actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:157,736 ; actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:51 (Envelope.apply sustituye noSender por deadLetters) ; actor-tests/src/test/scala/org/apache/pekko/actor/ActorSelectionSpec.scala:281-285
- **Alternativas:** (a) tell(msg, Option<&ActorRef>) y sender() devuelve siempre un ActorRef (deadLetters por defecto) / (b) sender() devuelve Option<ActorRef> / (c) ActorRef con variante NoSender
- **Recomendación:** (a): iguala el observable de Pekko (el receptor siempre ve deadLetters); DeadLetterActorRef usa sí mismo como sender por defecto (ActorRef.scala:736) y debe replicarse [2026-10-31 cierre documental] Clasificación: representación que conserva el contrato. Resuelto leyendo: el receptor SIEMPRE ve un ActorRef (deadLetters si no hay emisor: Envelope.apply y ActorCell.sender); sólo DeadLetterActorRef usa `this` como sender implícito. Consecuencia observable: no existe sender ausente en el receptor. Bloquea: `impl` de AC-REF-002/005/024. Puede avanzar: el resto de REF y todo CELL (la elección sólo afecta a la firma de tell/sender).
- **Filas afectadas:** AC-REF-002 ; AC-REF-005 ; AC-REF-024
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-REF-2 — Props sin reflexión: formas classOf + args, IndirectActorProducer y InstantiationException

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Props.scala:32-124 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:622-640,667-674 ; actor/src/main/scala/org/apache/pekko/actor/IndirectActorProducer.scala:51-77 ; actor/src/main/scala/org/apache/pekko/actor/AbstractProps.scala:33-41 ; actor/src/main/scala/org/apache/pekko/util/Reflect.scala:95-124 ; actor-tests/src/test/scala/org/apache/pekko/util/ReflectSpec.scala:38-62
- **Alternativas:** (a) sólo closures y constructores tipados (Props::new(|| A)) / (b) además un registro de fábricas por nombre (Q-X-2) para clases por nombre / (c) macros de derive
- **Recomendación:** (a) más (b) para configuración por nombre; las formas reflexivas puras (classOf con args null, mensaje de InstantiationException, validación de firma de constructor) se marcan como diferencia observable aceptada; la fila sigue en alcance hasta que el Owner decida [2026-10-31 cierre documental] Clasificación: divergencia funcional parcial (exclusión de reflexión). Consecuencias observables enumeradas al contrastar AC-REF-008: se pierden `Props(classOf[A], args…)` con resolución de constructor por tipos, los mensajes de IllegalArgumentException de `Reflect.findConstructor`/`Props.validate` ("no matching constructor found…", "multiple matching constructors found…", "must not be abstract", "must be subClass of …") y "unknown actor creator"; el error de configuración temprano (en `Props(...)`) pasa a ser error de compilación. Se conservan la fábrica por closure, una fábrica nueva por incarnation y `actorClass` para elegir mailbox. Bloquea: `impl` de AC-REF-008 y la parte reflexiva de AC-REF-007.1/.2; AC-CELL-002.2 sólo en el texto de InstantiationException. Puede avanzar: Props con closure + trait ActorFactory, AC-CELL-002.1, AC-CELL-026.
- **Filas afectadas:** AC-REF-007.1 ; AC-REF-007.2 ; AC-REF-008 ; AC-CELL-002.2
- **Unidades afectadas:** REF ; CELL
- **Origen:** classic-cell

### Q-REF-3 — Serialización Java de ActorRef (writeReplace / readResolve / SerializedActorRef)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:471-496 ; actor-tests/src/test/scala/org/apache/pekko/actor/ActorRefSpec.scala:288-365
- **Alternativas:** (a) conservar sólo el contrato path→ref con serialized_actor_path y resolve_actor_ref, sin formato Java / (b) implementar un serializador propio equivalente a SerializedActorRef (string de path) / (c) no soportar
- **Recomendación:** (a)+(b): conservar el mensaje IllegalStateException "Trying to deserialize a serialized ActorRef without an ActorSystem in scope…" como error del resolver cuando no hay sistema en el contexto de deserialización [2026-10-31 cierre documental] Clasificación: exclusión de alcance (serialización Java) + representación (contrato path→ref). Consecuencia: no hay writeReplace/readResolve ni SerializedActorRef; se conserva el error de resolución sin sistema en contexto. Bloquea: `impl` de AC-REF-023 (A1–A3 se portan a serialized_actor_path/resolve_actor_ref). Puede avanzar: todo lo demás; la serialización de ActorRef por la unidad SER es independiente.
- **Filas afectadas:** AC-REF-023
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-REF-4 — Restricción "los actores sólo se crean vía actorOf" (ActorInitializationException al usar new)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:495-506 ; actor-tests/src/test/scala/org/apache/pekko/actor/ActorRefSpec.scala:148-175
- **Alternativas:** (a) estructural: el contexto es un parámetro y el error es imposible; el caso se marca no aplicable / (b) emular con un guard de runtime
- **Recomendación:** (a) con justificación escrita; el test upstream no se porta [2026-10-31 cierre documental] Clasificación: representación (la restricción pasa a ser estructural). Resuelto leyendo: el único mecanismo es el thread-local `contextStack` (ActorCell.scala:622-640); en Rust el contexto es parámetro, por lo que el error es inalcanzable. Consecuencia: AC-REF-006 se marca no aplicable (requiere confirmación del Owner para cerrarla como no aplicable en `validation`). Bloquea: sólo el cierre de AC-REF-006. Puede avanzar: todo.
- **Filas afectadas:** AC-REF-006
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-REF-5 — Creación asíncrona de top-level (system.actorOf vía RepointableActorRef/UnstartedCell) frente a síncrona (context.actorOf)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala:659-719 ; actor/src/main/scala/org/apache/pekko/actor/RepointableActorRef.scala:95-135,204-326 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala:58-64 ; actor/src/main/scala/org/apache/pekko/actor/RepointableActorRef.scala:112-135,225-251,268-304 ; actor-tests/src/test/scala/org/apache/pekko/actor/ActorSystemSpec.scala:300-326 ; actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:206-216 ; actor-tests/src/test/scala/org/apache/pekko/dispatch/PriorityDispatcherSpec.scala:72-75
- **Alternativas:** (a) crear siempre la celda de forma síncrona preservando observables / (b) reproducir UnstartedCell con cola previa y lock con unstarted-push-timeout / (c) cola previa sin lock
- **Recomendación:** (a) si se prueba que los observables coinciden: mensajes enviados justo tras actorOf se entregan en orden, los mensajes de sistema encolados antes se entregan primero, y Supervise llega al guardián antes de la celda real; si no se puede, (b). Impacta pekko.actor.unstarted-push-timeout (reference.conf:145) [2026-10-31 cierre documental] Clasificación: arquitectura. Incertidumbre resuelta leyendo y enumerando observables (AC-REF-020): una creación síncrona CONSERVA orden por emisor, sistema antes que usuario, `Create` primero y `Supervise` antes de procesar mensajes; PIERDE (1) `pekko.actor.unstarted-push-timeout` (la clave quedaría aceptada y sin efecto), (2) el descarte con Warning por lock/cola llena de la `UnstartedCell`, (3) la ventana en que un top-level con mailbox de prioridad procesa en orden de llegada (con creación síncrona SÍ ordena por prioridad desde el primer mensaje), (4) `isStarted`/`UnstartedCell` observables. Recomendación: (a) aceptando explícitamente (1)–(4) como diferencias, o (b) si el Owner exige paridad completa. Bloquea: `impl` de AC-REF-020, AC-CELL-016 y AC-CELL-027. Puede avanzar: AC-REF-003, AC-CELL-002.x, 007.x, 008.x, SUP y DW (no dependen de esta elección).
- **Filas afectadas:** AC-REF-020 ; AC-CELL-016 ; AC-CELL-027
- **Unidades afectadas:** REF ; CELL
- **Origen:** classic-cell

### Q-REF-6 — Visibilidad de accesores internos usados por tests y testkit (ActorRef.isTerminated, underlying, children)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:173,309,389 ; actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:210 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:249-367 ; actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:316-322
- **Alternativas:** (a) pub(crate) más un módulo testkit con reexport / (b) pub con doc hidden / (c) no exponer
- **Recomendación:** (a): los specs portados necesitan isTerminated y el estado de mailbox [2026-10-31 cierre documental] Clasificación: arquitectura (visibilidad). Se necesitan accesores internos para portar los specs (isTerminated, underlying.mailbox.isSuspended, children, props). Consecuencia: tests de integración dependen de un módulo `testkit` con reexport. Bloquea: la validación (no la `impl`) de AC-REF-001.x, AC-REF-019 y AC-CELL-031. Puede avanzar: toda la implementación.
- **Filas afectadas:** AC-REF-001.1 ; AC-REF-001.2 ; AC-REF-019 ; AC-CELL-031
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-REF-7 — Identify enviado a deadLetters sin sender

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:708-710 ; oraculo 2.0.0: NullPointerException en el tell
- **Alternativas:** (a) publicarlo como DeadLetter (conducta actual) / (b) descartarlo / (c) panic en el tell
- **Recomendación:** (a). Consecuencia: tell no falla donde Pekko lanza NullPointerException. Bloquea el cierre de AC-REF-013.
- **Filas afectadas:** AC-REF-013
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-REF-9 — Identify sin sender por ActorSelection (sin destino, bajo /deadLetters o a /deadLetters)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:673-676,708-710 ; sonda 2.0.0: NullPointerException
- **Alternativas:** (a) publicarlo como DeadLetter (conducta actual) / (b) descartarlo / (c) panic en el tell
- **Recomendación:** (a). Consecuencia: tell no falla donde Pekko lanza NullPointerException. Bloquea el cierre de AC-REF-014 y AC-REF-013.
- **Filas afectadas:** AC-REF-014
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-REF-13 — Cómo se acredita child/getChild/findChild/children donde la API de Rakka no deja observar lo mismo que Pekko

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala:46-57 (child = Option(getChild), findChild = Optional.ofNullable(getChild)) ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:157-167 (Pekko advierte que children y child no son thread-safe ni deben usarse fuera del hilo que procesa los mensajes del actor) ; crates/rakka-actor/src/actor/props.rs ActorContext ; cases cn-existence-of-children, cn-reserved-name
- **Alternativas:** (a) Rakka sólo tiene `child() -> Option`, y getChild/findChild se acreditan por la fuente y, para findChild de un hijo existente, por el golden oracle-only MBX-AC-01 (childFound=true, que el twin Rust asegura con child()); ningún caso graba getChild ni findChild de un nombre ausente, y un arnés Rust sólo podría copiar el resultado de child() en los tres, copias que no son evidencia; un nombre reservado se acredita con evidencia indirecta, por actorSelection (directa y con comodín, no por ActorContext) y el test del contenedor; la lectura desde fuera del actor no se expresa (conducta actual) / (b) añadir los alias y una API para leer los hijos desde fuera del actor
- **Recomendación:** (a). Consecuencia: el código de Pekko que lee `context` desde otro hilo (no soportado según su propia advertencia) o de forma reentrante durante actorOf no tiene equivalente. Bloquea el cierre de AC-REF-010.
- **Filas afectadas:** AC-REF-010
- **Unidades afectadas:** REF
- **Origen:** classic-cell

### Q-RT-1 — Routing en el hilo del emisor y Router inmutable: mensajes dinamicos y estado atomico

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** RoutedActorCell.scala:147-152; Router.scala:110-185 | Cierre 2026-10-31: Clasificacion: arquitectura (ruteo en el hilo del emisor) con representacion que conserva el contrato. Resuelto por lectura: RoutedActorCell.scala:147-152 (ruteo en el emisor, mailbox solo para mensajes de gestion) y RoundRobinSpec:163-210.
- **Alternativas:** (a) Router en ArcSwap con ruteo en el tell del emisor (paridad); (b) actor-router con cola propia (mas simple, cambia el hilo y el orden)
- **Recomendación:** (a) paridad observable; mensajes Box<dyn Any> (Q-X-3). Consecuencias: orden entre emisores y atomicidad del Router (copy-on-write). Bloquea AC-RT-001, 002, 005, 006, 007; la logica pura (RoundRobin/Random/Broadcast select) puede avanzar.
- **Filas afectadas:** AC-RT-001;AC-RT-002;AC-RT-005;AC-RT-006;AC-RT-007
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-2 — Mensajes de gestion del router y ciclo de vida del router actor

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** RoutedActorCell.scala:65-114,159-218 | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (nombres de mensajes de gestion). Resuelto por lectura: RoutedActorCell.scala:159-218 (detalle en AC-RT-003.2 A5/A6 y 003.3).
- **Alternativas:** (a) replicar GetRoutees/AddRoutee/RemoveRoutee/AdjustPoolSize y Terminated->evict; (b) API tipada separada
- **Recomendación:** (a), con los mismos nombres de mensaje. Consecuencias: AdjustPoolSize no detiene un pool vacio; GetRoutees/Terminated. Bloquea AC-RT-003.1-.3.
- **Filas afectadas:** AC-RT-003.1;AC-RT-003.2;AC-RT-003.3
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-3 — Router config via HOCON: type-mapping, FQCN custom, fromConfig por router

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** reference.conf:155-170; Deployer.scala:233-290; Resizer.scala:69-80 | Cierre 2026-10-31: Clasificacion: arquitectura (registro de fabricas por nombre, Q-X-2) + HOCON (Q-X-1). Resuelto por lectura: Deployer.scala:233-290 y reference.conf:155-171.
- **Alternativas:** (a) tabla de fabricas por nombre (Q-X-2) leyendo las mismas claves; (b) solo API programatica
- **Recomendación:** (a) misma sintaxis HOCON (Q-X-1) y mismas claves. Consecuencias: configuracion de routers y resizers por HOCON. Bloquea AC-RT-004, 013.3, 016 y la creacion de AC-RT-014 desde configuracion; los constructores programaticos pueden avanzar.
- **Filas afectadas:** AC-RT-004;AC-RT-013.3;AC-RT-016
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-5 — ConsistentHashing: serializacion de claves arbitrarias y MurmurHash exacto

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ConsistentHashing.scala:175-260 (AnyRef -> SerializationExtension); MurmurHash.scala:127-141 | Cierre 2026-10-31: Clasificacion: divergencia funcional acotada (claves no String/bytes) + representacion exacta para String/bytes. Resuelto por lectura: ConsistentHashing.scala:226-247 y MurmurHash.scala:127-141; ConsistentHashingRouterSpec:81-96 usa claves Int y case class (serializadas con Java).
- **Alternativas:** (a) claves String/bytes con hash identico; resto via trait `ConsistentHashKey` propio (difiere de Pekko); (b) replicar serializacion Java (imposible)
- **Recomendación:** (a); documentar diferencia observable para claves no String/bytes. Consecuencias: solo el reparto de claves que no son String/Array[Byte]. Bloquea la paridad exacta de AC-RT-009.1 A2; AC-RT-009.2/.3 (puras) pueden avanzar y validarse contra el oraculo.
- **Filas afectadas:** AC-RT-009.1;AC-RT-009.2;AC-RT-009.3
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-6 — Discrepancias doc/codigo en ScatterGather y TailChopping (excepcion y texto)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ScatterGatherFirstCompleted.scala:41-42 (doc: AskTimeoutException) vs :62 (TimeoutException "Timeout due to no routees"); TailChopping.scala:105 ("[$within.toMillis} ms]") | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato (tipo de excepcion) / divergencia funcional solo para el texto con defecto de formato de TailChopping. Resuelto por lectura: ScatterGatherFirstCompleted.scala:62 usa TimeoutException (spec lo afirma, ScatterGatherFirstCompletedSpec:108-114); TailChopping.scala:104-105 interpola `$within.toMillis}` (el literal "[<within>.toMillis} ms]", p. ej. "[300 milliseconds.toMillis} ms]").
- **Alternativas:** (a) replicar el codigo exactamente (tipo y texto, incluido el defecto de formato); (b) corregir al comportamiento documentado
- **Recomendación:** (a) replicar el codigo (spec afirma TimeoutException en ScatterGatherFirstCompletedSpec:113); el texto de TailChopping como diferencia a decidir por el Owner. Consecuencias: texto del AskTimeoutException de TailChopping (no afirmado por TailChoppingSpec:105-121). Bloquea solo AC-RT-011 A5; el resto de RT-010/011 puede avanzar.
- **Filas afectadas:** AC-RT-010;AC-RT-011
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-7 — BalancingPool: dispatcher de mailbox compartido (BalancingDispatcher) y specs pending upstream

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Balancing.scala:116-144; BalancingSpec.scala:133-165 (pending) | Cierre 2026-10-31: Clasificacion: arquitectura (dispatcher de cola compartida, AC-DSP-012). Resuelto por lectura: BalancingSpec:133-165 pending upstream (akka/akka#30860); solo los tests de nombres (:167-178) estan vigentes.
- **Alternativas:** (a) cola multiconsumidor compartida; (b) work-stealing entre mailboxes
- **Recomendación:** (a); depende de AC-DSP-012; los tests de reparto upstream estan pending: validar con aserciones propias. Consecuencias: reparto de trabajo en BalancingPool. Bloquea AC-RT-012; sin AC-DSP-012 no hay forma de validar el reparto, si de los nombres de dispatcher.
- **Filas afectadas:** AC-RT-012
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-8 — Listeners requiere ActorRef ordenable (TreeSet) y semantica de duplicados

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Listeners.scala:37-47 | Cierre 2026-10-31: Clasificacion: representacion que conserva el contrato. Resuelto por lectura: Listeners.scala:37-58 (TreeSet[ActorRef], idempotente).
- **Alternativas:** (a) BTreeSet<ActorRef> con Ord por path+uid; (b) Vec con orden de insercion
- **Recomendación:** (a) paridad con TreeSet (orden e idempotencia). Consecuencias: orden de entrega de gossip. Bloquea AC-RT-015 y AC-FSM-002 A10 solo en el orden.
- **Filas afectadas:** AC-RT-015;AC-FSM-002
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-RT-9 — Resizer optimo: reloj y aleatoriedad inyectables, desempate en optimize y defecto de upper-bound entre constructor y reference.conf

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** OptimalSizeExploringResizer.scala:148-166 (estado mutable, ThreadLocalRandom, LocalDateTime/System.nanoTime), :299 (`minBy` sobre un Map inmutable: en empate de duraciones el resultado depende del orden de iteracion de Scala), :129-139 (upperBound = 30) frente a reference.conf:304 (upper-bound = 10). MetricsBasedResizerSpec:348-364 no incluye empates.
- **Alternativas:** (a) Clock y Rng inyectables, BTreeMap y desempate por menor tamano, documentado como diferencia no observable en specs; (b) replicar el orden de iteracion de Scala (imposible de forma estable para Map de mas de 4 entradas)
- **Recomendación:** (a). Consecuencias: la secuencia aleatoria y el desempate no son reproducibles contra Pekko; los valores por defecto del constructor (30) y de la configuracion (10) se mantienen distintos como en Pekko. Bloquea solo la validacion diferencial de empates (AC-RT-014 A9); no bloquea nada mas.
- **Filas afectadas:** AC-RT-014
- **Unidades afectadas:** RT
- **Origen:** classic-patterns

### Q-SCH-3 — Mensajes de timer: tipo de mensaje interno y entrega al actor

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TimerSchedulerImpl.scala:28-164; Timers.scala:52-70; TimerSpec.scala:189-317 (se ejecuta con Timers y con FSM); ReceiveTimeoutSpec.scala:191-212
- **Alternativas:** (a) Envelope especial de timer con generación interceptado antes de receive; (b) mensaje normal
- **Recomendación:** [Clasificación: representación que conserva el contrato; depende de Q-X-3] (a) sobre interno de timer (key, generación, propietario, influencia en receive-timeout) interceptado antes de receive y del stash; auto-recibidos por la vía de autoReceive. Bloquea AC-SCH-011/012/013 hasta Q-X-3; no bloquea el resto del grupo.
- **Filas afectadas:** AC-SCH-011,AC-SCH-012,AC-SCH-013
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch

### Q-SCH-5 — API de `scheduleOnce`, `scheduleWithFixedDelay` y `scheduleAtFixedRate`: tipo del retardo y executor implícito

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Scheduler.scala:355-419 (delay: FiniteDuration; implicit ExecutionContext y sender); LightArrayRevolverScheduler.scala:181-186,223-253 (delay <= 0 envía de inmediato, sea cero o negativo); crates/rakka-actor/src/util/clock.rs (FixedDelayScheduler ya usa std::time::Duration)
- **Alternativas:** (a) `std::time::Duration` y sin parámetro de executor: el envío corre en el dispatcher por defecto; (b) duración con signo (i64 nanosegundos, como `Timeout`, Q-UTIL-1); (c) parámetro de executor explícito
- **Recomendación:** (a), implementada provisionalmente: un retardo negativo no se puede expresar (en `scheduleOnce` y en el retardo inicial Pekko lo trata como cero; como `delay` de `scheduleWithFixedDelay` lanza `IllegalArgumentException`); el port aún no expone ningún ExecutionContext. Un retardo de más de i64::MAX ns (inexpresable en Pekko) se rechaza como demasiado lejano, con los segundos saturados en el texto. [2026-11-29, alcance ampliado] La misma forma tiene `schedule_at_fixed_rate` (AC-SCH-003): un intervalo o retardo inicial negativo no se puede expresar (un intervalo negativo es en Pekko `IllegalArgumentException`) y no hay parámetro de executor
- **Filas afectadas:** AC-SCH-001,AC-SCH-003
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch

### Q-SCH-13 — Reparto de aserciones entre AC-SCH-009 y AC-DSP-001: el TaskRunOnClose sólo necesita scheduler y driver

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:188-209 (close(): runTask 190-198; TaskRunOnClose se ejecuta directo o dentro de un TaskHolder, 200-206) ; actor-tests/src/test/scala/org/apache/pekko/actor/SchedulerSpec.scala:665-686 (un Future ejecuta `driver.close()` y `sched.close()` en `system.dispatcher`, :669; `import system.dispatcher` en :667 y :690 es el ExecutionContext implícito que exige scheduleOnce, :692-694) ; actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:247,287 (el dispatcher programa su `shutdownAction` como `Scheduler.TaskRunOnClose`)
- **Alternativas:** (a) la aserción «run TaskRunOnClose» de AC-SCH-009 sólo usa el scheduler y su driver (close() ejecuta TaskRunOnClose en el hilo que cierra, sin ExecutionContext, :190-206), por lo que AC-SCH-009 no depende de AC-DSP-001. Distinción: responsabilidades del scheduler y del driver = programar, cerrar y ejecutar TaskRunOnClose; dependencia de ExecutionContext = el parámetro implícito de scheduleOnce, que SchedulerSpec:667,690 obtiene de `system.dispatcher` y que TaskHolder usa para las tareas normales (:392-411), no para TaskRunOnClose al cerrar; esa dependencia es una entrada de la prueba, no del cierre, y su coste en AC-SCH-009 lo pondera el Owner. Ejecución síncrona al cerrar (el cierre corre TaskRunOnClose en el hilo que cierra) no equivale a ausencia de dependencias del dispatcher: el Future de :669 corre en `system.dispatcher` y el dispatcher es consumidor de TaskRunOnClose (AbstractDispatcher:247,287); la relación AC-SCH-009 → AC-DSP-001 se conserva. Q-DSP-10 (accepted, decisión temporal) exige la resolución definitiva del apagado de dispatchers antes de cerrar AC-DSP-001 y no se modifica aquí / (b) mantener la dependencia y cerrar AC-SCH-009 sólo con AC-DSP-001
- **Recomendación:** (a). Sigue `proposed` hasta autorización explícita del Owner; sólo si la acepta, un lote documental posterior corregiría el depends_on de AC-SCH-009 (hoy se conserva AC-DSP-001)
- **Filas afectadas:** AC-SCH-009 ; AC-DSP-001
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch

### Q-SCH-14 — AC-SCH-009 = reinicio del hilo del timer + clearAll + log.error; log.info y relanzamiento pasan a AC-SCH-015

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:307-329
- **Alternativas:** (a) `run()` de LightArrayRevolverScheduler.scala: `log.error` (:311, AC-SCH-009); con `stopped` nulo (:313) el reinicio del hilo, AC-SCH-009: `newThread` (:314), `thread.start()` (:316) y, tras el try/catch, `timerThread = thread` (:323, se ejecuta también si el arranque falló), con `log.info` (:315) en AC-SCH-015; si el arranque falla, `log.error` (:319), `stopped.set` (:320) y `clearAll()` (:321), AC-SCH-009; con `stopped` no nulo (:324-326) `p.success(clearAll())`, AC-SCH-009; el reinicio del hilo no es el relanzamiento de la excepción: `throw t` (:328, fuera del match, en ambas ramas) = AC-SCH-015. Solapamiento con el contrato vigente de AC-SCH-015, que ya cubre crear el hilo nuevo con el mismo Runnable (`thread.start()`), los dos `log.error` (:311 y :319) y declarar el scheduler parado (`stopped.set`, :320); el contrato vigente de AC-SCH-009 cubre `close()`, no el reinicio del hilo. La asignación propuesta no es la contractual vigente; ningún contrato se modifica y el solapamiento no se resuelve sin autorización del Owner / (b) todo en AC-SCH-009
- **Recomendación:** (a). S-C2 implementa las dos ramas de clearAll (arranque fallido y parada solicitada, ambas con el scheduler parado) o AC-SCH-009 no cierra
- **Filas afectadas:** AC-SCH-009 ; AC-SCH-015
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch

### Q-SER-2 — Java serialization (JavaSerializer, DisabledJavaSerializer, java.io.Serializable, JavaSerializer.currentSystem, serialización Java de ActorRef)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Serializer.scala:306-418; reference.conf:761-778,799-831; SerializeSpec.scala:372-374,402-511; SerializationSetupSpec.scala:170-212; DisabledJavaSerializerWarningSpec.scala:42-68; ActorRef.scala:462-496
- **Alternativas:** (a) Excluir toda la serialización Java incluyendo el id 1 y los avisos; (b) mantener solo DisabledJavaSerializer (id 1 reservado, warnings Security y excepciones con texto exacto) y la lógica de avisos, sin JavaSerializer habilitado; (c) emular JavaSerializer con un formato propio
- **Recomendación:** (b): allow-java-serialization siempre efectivo en off; "enabled" propuesto como exclusión (sin equivalente razonable en Rust); la fila AC-SER-013 sigue en alcance con impl=pending hasta que el Owner decida. La tabla por defecto conserva el binding "Serializable -> java" como entrada vacía documentada | Clasificación (cierre documental 2026-10-31): exclusión de alcance (Java serialization) con divergencia funcional declarada.
- **Filas afectadas:** AC-SER-003.5; AC-SER-004.1; AC-SER-004.2; AC-SER-013
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SER-3 — Información de transporte (thread-local) y serialización de ActorRef con address externa

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Serialization.scala:46-141,170-177,282-295; ActorRefProvider.scala:764-780; ActorRef.scala:471-486 (el límite de remote queda fuera del módulo)
- **Alternativas:** (a) task_local/thread_local con TransportInformation; (b) parámetro explícito SerializationContext en Serializer::to_binary/from_binary; (c) solo address por defecto del sistema local (sin Information)
- **Recomendación:** (b) para serializadores de usuario nuevos más (a) interno para compatibilidad con serializadores que consultan la información; sin remote solo hace falta el caso local. Documentar que el valor se pierde al cambiar de hilo | Clasificación (cierre documental 2026-10-31): representación que conserva el contrato.
- **Filas afectadas:** AC-SER-001.3; AC-SER-007.1; AC-SER-007.2
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SER-4 — Verificación serialize-messages/serialize-creators con mensajes dinámicos y Props como closures

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Dispatch.scala:171-223; Children.scala:280-309; SerializeSpec.scala:308-362; reference.conf:129-140
- **Alternativas:** (a) verificar solo tipos registrados en el registry y fallar el resto como Pekko falla lo no enlazado; (b) verificación opt-in por tipo con un marker NoSerializationVerificationNeeded invertido; (c) no portar serialize-creators (Props de Rust son closures sin args reflectivos) pero sí serialize-messages
- **Recomendación:** (a) para serialize-messages y (c) para serialize-creators, con `Props::with_serializable_args` opcional si se quiere paridad; la clave se acepta siempre. Los tests que dependen de serialize-messages=on (varios specs de Pekko) funcionarán con mensajes registrados | Clasificación (cierre documental 2026-10-31): divergencia funcional parcial (serialize-creators) y representación (serialize-messages).
- **Filas afectadas:** AC-SER-008.1; AC-SER-008.2
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SER-5 — Serializadores asíncronos y camino síncrono bloqueante con warning

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** AsyncSerializer.scala:52-71 (Await.result Duration.Inf + warning); AsyncSerializeSpec.scala:111-137; Q-X-4
- **Alternativas:** (a) Futures como async fn y camino síncrono con block_in_place/hilo dedicado + warning idéntico; (b) camino síncrono devuelve Err("Async serializer called synchronously") en vez de bloquear; (c) sin camino síncrono
- **Recomendación:** (a): preserva el contrato observable (warning de 1 línea y resultado) y documenta que bloquear dentro del runtime requiere runtime multihilo; CompletionStage no se porta | Clasificación (cierre documental 2026-10-31): representación que conserva el contrato.
- **Filas afectadas:** AC-SER-006
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SER-6 — Alcance de SER en esta fase: serialización local, claves solo-remote y detección de ciclos de extensión

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** inventario AC-SER-001 nota "Q: alcance"; reference.conf:852-880 (max-decompressed-size y protobuf allowed-classes los consumen remote/cluster); ActorSystem.scala:1167-1192 (espera creation-timeout); grep sin consumidores de allowed-classes en pekko-actor
- **Alternativas:** (a) Portar toda la serialización local ahora (la necesitan serialize-messages y Persistence/Remote luego); (b) diferir SER hasta que exista un consumidor; (c) portar solo el SPI y los primitivos
- **Recomendación:** (a) ordenada tras EXT; las claves protobuf se aceptan sin efecto; detectar ciclo de inicialización de extensión de inmediato (error con el mismo texto) en vez de esperar creation-timeout, anotando la diferencia de latencia | Clasificación (cierre documental 2026-10-31): exclusión de alcance temporal (secuencia de entrega).
- **Filas afectadas:** AC-SER-010; AC-SER-012; AC-SER-014
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SER-7 — null en el SPI de serialización

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Serializer.scala:432-460; SerializeSpec.scala:245-250
- **Alternativas:** (a) no aplicable: None sólo en find_serializer_for y () como resultado de NullSerializer; toBinary(null)=null de ByteArraySerializer no se puede expresar, ni null en LongSerializer/IntSerializer, que en Pekko da 8/4 bytes a cero, también en la forma buffer (oráculo se: NULL-long, NULL-long-buffer, NULL-int, NULL-int-buffer); (b) Option en todo el SPI; (c) mantener partial
- **Recomendación:** (a)
- **Filas afectadas:** AC-SER-002 ; AC-SER-003.1 ; AC-SER-003.2
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SER-8 — Texto de un objeto arbitrario en 'Non boolean flag: <o>'

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** PrimitiveSerializers.scala:179-205; oráculo se: WRITE-bool-string
- **Alternativas:** (a) mostrar String/i32/i64 y 'an undeclared object' para el resto; (b) mostrar el nombre de clase declarado; (c) exigir Display en los mensajes
- **Recomendación:** (a), implementada provisionalmente
- **Filas afectadas:** AC-SER-003.4
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser

### Q-SUP-4 — Throwable con cadenas de causas largas: impl Drop impide mover sus campos por valor

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** crates/rakka-actor/src/actor/fault.rs ; crates/rakka-actor/tests/classic_long_cause_chains.rs ; sonda desechable JDK 17 (hilo de 512 KiB): equals es identidad y toString nombra sólo el primer eslabón; printStackTrace de 1000 causas termina y con 10000 o más lanza StackOverflowError capturable
- **Alternativas:** (a) `impl Drop` iterativo en Throwable: con los campos encapsulados (Q-SUP-7) se leen por accesores y fuera del crate no se pueden asignar, `take` ni desestructurar; dentro del crate, mover un campo por valor, desestructurar por valor o usar la sintaxis de actualización de struct (`..otro`) falla con E0509; además el `PartialEq` manual quita la coincidencia estructural: un `const Throwable` ya no sirve como patrón /(b) campo `cause` de un tipo propio con el Drop iterativo (cambia el tipo público del campo) / (c) aceptar el aborto por desbordamiento de pila al soltar una cadena larga
- **Recomendación:** (a), implementada provisionalmente: es el cambio menor; el único uso del repositorio que movía un campo era el arnés classic-parity
- **Filas afectadas:** AC-SUP-018
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-5 — Qué superclases conoce Throwable cuando nadie las declara, y cómo declarar la de una clase sin instancia

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** crates/rakka-actor/src/actor/fault.rs known_superclass ; actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:269-300 (makeDecider ordena con isAssignableFrom)
- **Alternativas:** (a) conocer sólo las clases que el runtime lanza o nombra y las raíces Throwable, Error y Exception; cualquier otra, java.lang incluidas, es Exception salvo with_superclasses / (b) añadir una tabla de subclases del JDK (AssertionError, NumberFormatException, ...) / (c) un tipo público de clase (nombre y superclase) que usen Throwable y makeDecider
- **Recomendación:** (a), implementada provisionalmente: no emula el JDK (condición de Q-SUP-1). Consecuencia: Throwable::new("java.lang.AssertionError") sin declarar reinicia (Pekko escala) y un NumberFormatException sin declarar no es un IllegalArgumentException. (c) sólo es necesaria para la forma de makeDecider con pares CauseDirective, que ordena por jerarquía; la forma con lista de clases puede usar is_a y la de JDecider es una clausura
- **Filas afectadas:** AC-SUP-004 ; AC-SUP-012 ; AC-SUP-017
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-10 — PreRestartException.messageOption: si la carga del fallo conserva el mensaje que se procesaba

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:224-236 ; crates/rakka-actor/src/actor/fault.rs ; crates/rakka-actor/src/actor/cell.rs
- **Alternativas:** (a) no conservarlo / (b) `Throwable::message_option() -> Option<&AnyMessage>`, fuera de la igualdad y de Debug / (c) igual que (b) pero en la igualdad por identidad del Arc
- **Recomendación:** (a), implementada provisionalmente y sin respaldo del Owner: es dato específico de la excepción según la redacción de Q-DW-5 y Rakka no lo representa. PreRestartException es una case class y messageOption entra en su igualdad (Actor.scala:225-229): dos que difieren sólo en un mensaje de la misma clase son iguales en Rakka y distintas en Pekko; además un suscriptor de Error no puede leer el mensaje. Motivo del aplazamiento: un AnyMessage no tiene igualdad ni Debug, y un fallo que lo retenga suelta un valor del usuario allí donde se suelte el fallo
- **Filas afectadas:** AC-SUP-017 ; AC-CELL-007.1
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-14 — Traza de pila del texto de la parada de emergencia (`Logging.stackTraceFor`)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/event/Logging.scala:1165-1174 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:236-241 ; crates/rakka-actor/src/actor/cell.rs `no_stack_trace_text`
- **Alternativas:** (a) no añadir nada cuando el fallo tendría traza de la JVM: el texto termina en la clase / (b) añadir ` (clase: mensaje)` también en ese caso / (c) capturar un `std::backtrace::Backtrace` al lanzar y añadirlo
- **Recomendación:** (a), implementada provisionalmente: para una excepción NoStackTrace el texto es el de Pekko (caso es-handling-fails); para el resto Pekko añade un salto de línea y la traza de la JVM, que no existe en Rust, y no se añade nada. Mientras no se responda AC-SUP-016 sigue partial
- **Filas afectadas:** AC-SUP-016
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-16 — Supervisor sin instancia al procesar un `Failed`: Rakka usa la estrategia por defecto, Pekko desreferenciaría `actor` nulo

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:305-325 ; crates/rakka-actor/src/actor/cell.rs `handle_failure`
- **Alternativas:** (a) mantener la estrategia por defecto / (b) reproducir el NullPointerException de Pekko como fallo del supervisor
- **Recomendación:** (a), conducta actual. La diferencia sale de leer la fuente de Pekko (`actor.supervisorStrategy` con `actor` nulo, FaultHandling.scala:314): no hay caso del oráculo ni un camino reproducido que llegue ahí. Venía anotada sin número en AC-SUP-001; es de handleFailure (AC-SUP-002). Mientras no se responda, AC-SUP-002 no puede cerrar ese comportamiento
- **Filas afectadas:** AC-SUP-002
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-17 — restart_child y resume_child exigen causa (Pekko permite null en restartChild y resumeChild desde una estrategia propia)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:434-453 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:136-150 ; actor/src/main/scala/org/apache/pekko/actor/Actor.scala:224-247 ; crates/rakka-actor/src/actor/supervision/hooks.rs `restart_child`, `resume_child`
- **Alternativas:** (a) la causa es obligatoria (`&Throwable`) / (b) causa opcional en `restart_child`, `resume_child`, `pre_restart` y `post_restart`
- **Recomendación:** (a), conducta actual. Consecuencia: resumeChild(child, null) reanuda sin borrar el fallo (faultResume sólo llama clearFailed con causa) y no puede expresarse; (b) cambia la firma de los ganchos de `Actor`. Mientras no se responda AC-SUP-013 sigue partial
- **Filas afectadas:** AC-SUP-013
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-18 — Accesores de SupervisorStrategy quitados al añadir Custom (max_nr_of_retries, decide, is_all_for_one, logging_enabled)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** crates/rakka-actor/src/actor/supervision.rs ; actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:315-465
- **Alternativas:** (a) quedan sólo como campos de OneForOneStrategy y AllForOneStrategy / (b) restaurarlos en el enum devolviendo Option (None para Custom; decide necesitaría además un ActorContext), que cambia sus tipos de retorno y no es compatible
- **Recomendación:** (a), conducta actual: Pekko no tiene esos accesores en SupervisorStrategy (maxNrOfRetries es de cada estrategia) y ninguno puede restaurarse sin romper la firma. Sin consumidores fuera de las pruebas del crate
- **Filas afectadas:** AC-SUP-013 ; AC-SUP-021
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SUP-19 — Errores fatales de la JVM sin superclases declaradas: el decider los trata como Exception

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:542,579 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:353-359 ; actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:875-895 ; crates/rakka-actor/src/actor/supervision.rs (default_decider)
- **Alternativas:** (a) mantener: un nombre no declarado es Exception (Q-SUP-1) y el decider por defecto responde Restart / (b) dar a las clases fatales de la JDK su jerarquía también para los deciders (escalan, como un fatal declarado según Q-SUP-6) / (c) no supervisar errores fatales (revisa Q-SUP-6)
- **Recomendación:** (b), en una slice propia. Pekko no supervisa un StackOverflowError: handleNonFatalOrInterruptedException no lo atrapa y llega al uncaughtExceptionHandler, que con jvm-exit-on-fatal-error=on termina la JVM. Q-SUP-6 ya acepta que Rakka escale un fatal declarado; no cubre el no declarado, que hoy se reinicia aunque is_fatal responda true
- **Filas afectadas:** AC-SUP-004 ; AC-SYS-015
- **Unidades afectadas:** SUP
- **Origen:** classic-cell

### Q-SYS-1 — ¿Drop del último handle de ActorSystem termina el sistema? (close/AutoCloseable)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Pekko: sólo terminate()/close() explícitos o Using (ActorSystem.scala:1106-1110; ActorSystemScala213PlusSpec.scala:29-35); Drop no existe en JVM. Cierre 2026-10-31: close() hace terminate() + Await.result(whenTerminated, close-actor-system-timeout) y lanza TimeoutException si vence (ActorSystem.scala:1106-1110, Scaladoc 683-701); en AC-SYS-004 A4 terminate() no depende de ningún Drop.
- **Alternativas:** (a) sin Drop, `close_blocking`/`terminate` explícitos; (b) Drop termina de forma no bloqueante; (c) guarda opcional `SystemGuard`
- **Recomendación:** [Clasificación: arquitectura (ciclo de vida del handle)] (a) más guarda opcional (c) para tests; ninguna semántica implícita de Drop. Consecuencias observables: un test que olvide terminar el sistema deja tareas vivas (igual que en Pekko). Bloquea: sólo AC-SYS-014 (política de Drop); puede avanzar todo lo demás con close()/terminate() explícitos.
- **Filas afectadas:** AC-SYS-014
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-SYS-2 — Mapeo de error fatal JVM (OOM/StackOverflow/Error) a Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorSystem.scala:858-906: handler distingue NonFatal de fatal; jvm-exit-on-fatal-error=on (reference.conf:90) hace System.exit(-1). En Rust abort/OOM no es capturable y un panic en tarea de actor es un fallo normal (Q-X-5). Cierre 2026-10-31: el handler distingue NonFatal|InterruptedException|NotImplementedError|ControlThrowable (sólo loguea) de lo demás (stderr + log con marker SECURITY + System.exit(-1) o terminate()) (ActorSystem.scala:858-907).
- **Alternativas:** (a) fatal = panic fuera de actores + señal; (b) fatal = sólo `std::process::abort` (nada que manejar); (c) política configurable `FatalErrorPolicy`
- **Recomendación:** [Clasificación: arquitectura + divergencia funcional (OOM/stack overflow no capturables)] (c) con default ExitProcess para panics en hilos propios del sistema; documentar que OOM/stack overflow no son capturables. Consecuencias observables: un pánico en un hilo propio del sistema termina el proceso (o el sistema) en vez de la JVM; los errores no capturables (abort por OOM) no pasan por el handler. Bloquea: AC-SYS-015; el resto avanza.
- **Filas afectadas:** AC-SYS-015
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-SYS-3 — Filas JVM-específicas: ManifestInfo (mixed versions) y Main

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ManifestInfo.scala + ActorSystem.scala:1069; Main.scala:32-60 (deprecada). No hay MANIFEST ni classpath en Rust. Cierre 2026-10-31 (leídos ManifestInfo.scala y ManifestInfoSpec): la parte pura checkSameVersion(product, deps, versions) es portable y está afirmada por spec (ManifestInfoSpec.scala:20-44); sólo la lectura de META-INF/MANIFEST.MF (ManifestInfo.scala:116-155) es JVM. Main.scala:27-62 es trivial y está deprecado desde Akka 2.6.0.
- **Alternativas:** (a) implementar checkSameVersion puro + registro de versiones de crates en compilación; Main tras feature `deprecated`; (b) excluir la lectura de MANIFEST (única parte sin equivalente) y mantener el resto; (c) excluir ambas filas (requiere autorización explícita)
- **Recomendación:** [Clasificación: exclusión de alcance parcial (lectura de MANIFEST) + representación que conserva el contrato] Recomendación (b)+(a): conservar la función pura y el mensaje exactos, excluir sólo la lectura de manifests. Consecuencias observables: en un workspace de versión única el chequeo nunca falla salvo con mapa inyectado. Bloquea: nada (AC-SYS-020/021 pueden implementarse con (a)); si el Owner exige paridad de manifests, queda partial.
- **Filas afectadas:** AC-SYS-020 ; AC-SYS-021
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-SYS-4 — Protocolo RegisterTerminationHook sin remote/cluster

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Sólo lo usa RemoteActorRefProvider (fuera de alcance) y no hay test en pekko-actor (grep RegisterTerminationHook). ActorRefProvider.scala:295-374. Cierre 2026-10-31: grep sobre todo upstream: RegisterTerminationHook sólo aparece en ActorRefProvider.scala y remote/RemoteActorRefProvider.scala; el protocolo es private[pekko] (ActorRefProvider.scala:295-308) y SystemGuardian lo implementa en 331-374 (espera a que todos los hooks respondan TerminationHookDone antes de detener /system y parar los loggers).
- **Alternativas:** (a) implementar el protocolo completo con tests propios derivados del código; (b) dejar el hook sin consumidores y sin test; (c) marcar como excluido (requiere autorización)
- **Recomendación:** [Clasificación: exclusión de alcance vs. representación; decide el Owner] (a): es parte del comportamiento de /system y lo necesitarán extensiones; sin autorización de exclusión. Consecuencias observables: sin hooks, /system se detiene en cuanto termina /user (igual que Pekko sin consumidores). Bloquea: sólo AC-SYS-003.2 (sin spec) y la rama de espera de AC-SYS-002; el resto avanza.
- **Filas afectadas:** AC-SYS-003.2 ; AC-SYS-002
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-SYS-5 — Redacción de datos sensibles en Settings.toString

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorSystem.scala:488-491; Helpers.scala:180-192: sin valores de variables de entorno y reemplazo de `user.name` por `<username>`; ActorSystemSpec.scala:395-411 prueba con `${user.home}` (propiedad Java). Cierre 2026-10-31: renderWithRedactions = config.root.render(setShowEnvVariableValues(false)).replace(user.name, "<username>") (Helpers.scala:188-192); el spec (ActorSystemSpec.scala:395-411) afirma que ni el nombre de usuario ni user.home aparecen y que sí aparece <username>; la presencia de user.name en el texto proviene de las propiedades del sistema que ConfigFactory.defaultReference mezcla en la config.
- **Alternativas:** (a) igual: no mostrar valores de entorno y redactar el usuario del proceso; (b) redactar además el home
- **Recomendación:** [Clasificación: representación que conserva el contrato; incertidumbre resuelta por lectura] (a); el spec porteado usará `${HOME}`/`USER` como equivalente de las propiedades Java. Consecuencias: la redacción depende de si la config de rakka incluye variables de entorno/usuario (Q-X-1). Bloquea: nada; AC-SYS-022 y AC-SYS-012 avanzan con (a).
- **Filas afectadas:** AC-SYS-022
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-SYS-6 — Superficie JVM de ActorSystem: sobrecargas con ClassLoader, DynamicAccess y ThreadFactory

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorSystem.scala:193-328 (sobrecargas con ClassLoader), 909-918 (threadFactory, dynamicAccess), 849-856; ProviderSelection y proveedores se instancian por FQCN con DynamicAccess (ActorSystem.scala:967-975). Ningún spec depende de la firma con ClassLoader (ActorSystemDispatcherSpec.scala:57-85 usa name/config/defaultExecutionContext).
- **Alternativas:** (a) sin sobrecargas con ClassLoader ni accesores dynamicAccess/threadFactory; registro de fábricas (Q-X-2) y runtime (Q-X-4); (b) tipo opaco `ClassLoaderHandle` sin efecto; (c) exclusión explícita de estas APIs
- **Recomendación:** [Clasificación: exclusión de alcance parcial + arquitectura] (a). Consecuencias observables: las firmas con ClassLoader no existen; el comportamiento "carga por nombre" pasa a Q-X-2. Bloquea: nada; AC-SYS-001.2/013/018 avanzan con (a).
- **Filas afectadas:** AC-SYS-001.2 ; AC-SYS-013 ; AC-SYS-018
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-SYS-10 — registerOnTermination: callback de usuario que lanza InterruptedException

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorSystem.scala:1354 (andThen no captura InterruptedException); actor/termination.rs run; lectura de fuente, sin oráculo ni test
- **Alternativas:** (a) fallar whenTerminated como Pekko; (b) informar el error y completar con éxito (conducta actual)
- **Recomendación:** (a).
- **Filas afectadas:** AC-SYS-006
- **Unidades afectadas:** SYS
- **Origen:** classic-system

### Q-T-ADP-2 — Que reglas de ActorAdapter sobreviven bajo runtime tipado nativo (Q-X-8 b)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorAdapter.scala:87-362
- **Alternativas:** (a) mantener las 4 familias (despacho, resultado, hooks, supervision de hijos); (b) re-especificarlas en el modelo nativo y validar solo contra goldens
- **Recomendación:** [Arquitectura; depende de Q-X-8] (a) las 4 familias como lista de reglas verificables (despacho AT-ADP-006.1, resultado 006.2, hooks 006.3, supervision de hijos 006.4); sus aserciones A# ya no dependen del adaptador clasico. Consecuencias observables: ninguna distinta si las reglas se conservan en el interprete. Bloquea: nada si Q-X-8 elige (b) (las reglas pasan al interprete nativo); con Q-X-8 (a) se implementan en la capa de compatibilidad. Puede avanzar: AT-ADP-006.* como especificacion. [Recomendacion previa: (a) como lista de reglas verificables]
- **Filas afectadas:** AT-ADP-006.1;AT-ADP-006.2;AT-ADP-006.3;AT-ADP-006.4;AT-ADP-010
- **Unidades afectadas:** ADP
- **Origen:** typed-extended

### Q-T-ADP-3 — Semantica de rethrowTypedFailure y supervision Stop por defecto del tipado spawneado desde clasico

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorAdapter.scala:168-172,236-261; actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/adapter/package.scala:57-77 | Cierre documental 2026-10-31: ClassicSupervisingTypedSpec:74-143 afirma Stop por defecto y Restart con supervise(restart); la rama rethrowTypedFailure no tiene spec directo (ActorAdapter.scala:168-172).
- **Alternativas:** (a) conservar ambos (Stop por defecto, FailedBehavior detiene en silencio); (b) unificar con el default restart del clasico
- **Recomendación:** [Divergencia funcional evitada: se conserva] (a). Consecuencias observables: un tipado spawneado desde clasico se detiene (no reinicia) ante un fallo no supervisado; FailedBehavior detiene en silencio salvo rethrow. Bloquea: AT-ADP-002/006.2/006.4 solo si Q-X-8 elige (a). Puede avanzar: el resto. [Recomendacion previa: (a): afirmado por ClassicSupervisingTypedSpec]
- **Filas afectadas:** AT-ADP-002;AT-ADP-006.2;AT-ADP-006.4
- **Unidades afectadas:** ADP
- **Origen:** typed-extended

### Q-T-ADP-4 — Mensaje de un tipo ajeno que llega a un actor tipado desde una referencia clasica

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorAdapter.scala:119-121 (msg.asInstanceOf[T], sin comprobacion por el borrado de tipos); crates/rakka-actor/src/actor/cell.rs:827-832 (un panic del handler se captura y pasa a ser un fallo del actor). Leido en el codigo; no hay un caso del oraculo que muestre que observa el usuario de Pekko.
- **Alternativas:** (a) fallo del actor: Err(Failure), y decide la supervision; cualquiera que tenga la referencia clasica puede hacer fallar al actor / (b) mensaje no manejado: se publica UnhandledMessage con el mensaje original y el actor sigue con el mismo Behavior / (c) descarte con otro informe (Dropped o un log)
- **Recomendación:** Sin recomendacion: la decide el Owner. En Rust no existe el cast sin comprobacion, asi que hay que elegir. Antes conviene grabar un caso del oraculo con un handler total y otro parcial. Impide cerrar la entrega de mensajes del adaptador; no afecta al interprete.
- **Filas afectadas:** AT-ADP-006.1
- **Unidades afectadas:** ADP
- **Origen:** typed-extended

### Q-T-ASK-1 — Taxonomia de errores de ask (TimeoutException vs error del destino) y conservacion del texto

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/AskPattern.scala:148-157; actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:729-735; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/AskSpec.scala:80-81,105-106 | Cierre documental 2026-10-31: AskSpec:71-82 y 96-107 afirman los prefijos "had already been terminated." y "Ask timed out on"; el texto largo y el IllegalArgumentException de timeout<=0 no los afirma ningun spec (AskPattern.scala:152-157; AskSupport.scala:729-735).
- **Alternativas:** (a) enum AskError con variantes y mensajes textuales identicos a Pekko; (b) un unico Timeout(String); (c) std::io::Error
- **Recomendación:** [Representacion que conserva el contrato] (a). Consecuencias observables: el texto del error de timeout y de destino terminado es identico (prefijos afirmados por spec; el resto, por oraculo). Bloquea: cierre de impl de AT-ASK-001 (mensajes). Puede avanzar: tipo AskError, ask vivo y respuesta tardia como DeadLetter. [Recomendacion previa: (a): conserva los prefijos "Ask timed out on" y "had already been terminated." que los tests afirman]
- **Filas afectadas:** AT-ASK-001;AT-ASK-002
- **Unidades afectadas:** ASK
- **Origen:** typed-extended

### Q-T-ASK-2 — Conservar o no la restriccion de ask a InternalRecipientRef

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/AskPattern.scala:120-127 | Cierre documental 2026-10-31: AskPattern.scala:117-127 es una restriccion transitoria declarada ("until native system is implemented"); ningun test la afirma (AT-ASK-004 A1).
- **Alternativas:** (a) permitir ask sobre cualquier RecipientRef; (b) replicar IllegalStateException con el mismo texto
- **Recomendación:** [Divergencia funcional minima, resuelta por lectura: la restriccion es accidental] (a) permitir ask sobre cualquier RecipientRef. Consecuencias observables: en Pekko un RecipientRef propio lanza IllegalStateException sincronico; en Rust no existiria ese error. Bloquea: nada (la fila AT-ASK-004 es internal-accidental). Puede avanzar: toda AT-ASK-*. [Recomendacion previa: (a): la restriccion es transitoria segun su propio mensaje; sin test que la afirme]
- **Filas afectadas:** AT-ASK-004
- **Unidades afectadas:** ASK
- **Origen:** typed-extended

### Q-T-BEH-2 — Colapsar receivePartial/receiveMessagePartial/transformMessages en cierres con Unhandled

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** PartialFunction no existe en Rust; Scala usa applyOrElse a Behaviors.unhandled (actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/Behaviors.scala:157-171) y actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/InterceptorImpl.scala:238-243 para transformMessages.
- **Alternativas:** (a) un solo receive con match que devuelve Behavior::Unhandled en el brazo _; transform_messages con Option<I>; (b) mantener variantes *_partial como alias de closures que devuelven Option<Behavior>.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Consecuencia observable: ninguna si el brazo no manejado devuelve Unhandled (se publica UnhandledMessage). No bloquea; puede avanzar con (a). | Recomendacion previa: (a) y documentar el alias (b) solo si el Owner quiere paridad de nombres.
- **Filas afectadas:** AT-BEH-008.1; AT-BEH-008.2; AT-BEH-008.3; AT-BEH-016
- **Unidades afectadas:** BEH
- **Origen:** typed-core

### Q-T-BEH-3 — Filtro por clase de interceptores (interceptMessageClass) y isSame

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** InterceptorImpl.receive usa interceptMessageClass.isAssignableFrom(msg.getClass) (actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/InterceptorImpl.scala:90-99); monitor, logMessages, withMdc y transformMessages usan ClassTag (actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/Behaviors.scala:206, 214, 284); TransformMessagesInterceptor pasa mensajes de otra clase al interno con cast sin chequeo (InterceptorImpl.scala:97).
- **Alternativas:** (a) funcion de proyeccion fn(&Outer)->Option<Inner> mas TypeId para isSame; (b) enums de protocolo exterior con variante para mensajes ajenos; (c) mantener Box<dyn Any> y downcast (alinea con Q-X-3).
- **Recomendación:** Clasificacion: representacion que conserva el contrato (con limite). Consecuencia observable: el filtro por clase solo es observable si el protocolo exterior es una jerarquia; en Rust equivale a la proyeccion. Bloquea el cierre de AT-BEH-013..019 en cuanto a firma; la semantica de aroundReceive/aroundSignal y la deduplicacion isSame pueden avanzar. | Recomendacion previa: (a) con isSame por TypeId y valor; los mensajes ajenos solo existen si el protocolo exterior es un enum (b); monitor no exige M: Clone (Q-T-BEH-7).
- **Filas afectadas:** AT-BEH-013; AT-BEH-014; AT-BEH-015; AT-BEH-016; AT-BEH-017; AT-BEH-018; AT-BEH-019
- **Unidades afectadas:** BEH
- **Origen:** typed-core

### Q-T-BEH-4 — narrow de Behavior y de ActorRef (contravarianza) y su identidad

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala:56 y actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ActorRefImpl.scala:29-31: narrow devuelve this, por lo que el ref estrechado es == al original; en Rust requiere envolver con From.
- **Alternativas:** (a) narrow como adaptador explicito (closure From) cuyo path/uid y Eq coinciden con el original; (b) mismo objeto con tipo borrado (Box<dyn Any>) y narrow sin costo (alinea con Q-X-3); (c) no portar narrow y pedir enums de protocolo.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Consecuencia observable: Eq/Hash/Ord por path+uid deben coincidir con el original (ActorRefImpl.scala:29-40). Bloquea la firma de narrow; no bloquea tell/igualdad. | Recomendacion previa: (a) con Eq/Hash/Ord por path+uid independientes del tipo de mensaje.
- **Filas afectadas:** AT-BEH-001; AT-BEH-022; AT-REF-001; AT-REF-003; AT-REF-005
- **Unidades afectadas:** BEH; REF
- **Origen:** typed-core

### Q-T-BEH-5 — AbstractBehavior en Rust: contexto por parametro y desaparicion de la clase de error 'wrong ActorContext'

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/AbstractBehavior.scala:48-51, 82-88; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/ActorThreadSpec.scala:188-277; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:46-51.
- **Alternativas:** (a) trait ActorBehavior<M> con on_message(&mut self, ctx, msg) y fabrica Fn por supervise, sin guardar el contexto; (b) replicar el contexto en el struct y los errores en runtime.
- **Recomendación:** Clasificacion: divergencia funcional (aceptable por diseño). Consecuencia observable: desaparece IllegalStateException de contexto equivocado y el rechazo de supervise(AbstractBehavior). Bloquea AT-BEH-010 y AT-SUP-013; el resto avanza. | Recomendacion previa: (a). Divergencia de forma aceptable porque elimina IllegalStateException de contexto equivocado y el rechazo de supervise(AbstractBehavior).
- **Filas afectadas:** AT-BEH-010; AT-SUP-013; AT-CTX-016
- **Unidades afectadas:** BEH; SUP; CTX
- **Origen:** typed-core

### Q-T-BEH-6 — MDC y logMessages sobre backend de logging (tracing) en vez de MDC thread-local

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/WithMdcBehaviorInterceptor.scala:44-117 usa org.slf4j.MDC (thread-local); actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/ActorLoggingSpec.scala:340-481.
- **Alternativas:** (a) span de tracing por mensaje con los campos del MDC y clave pekkoSource/pekkoAddress/sourceActorSystem/pekkoTags; (b) task-local propio; (c) no portar MDC.
- **Recomendación:** Clasificacion: arquitectura. Consecuencia observable: MDC visible solo via tracing; claves pekkoSource/pekkoAddress/sourceActorSystem/pekkoTags a conservar. Bloquea AT-BEH-018/019 (dependen tambien de Q-X-7); no bloquea el resto de BEH. | Recomendacion previa: (a). Coordinar con el grupo LOG (AT-LOG-002) y Q-X-7.
- **Filas afectadas:** AT-BEH-018; AT-BEH-019
- **Unidades afectadas:** BEH
- **Origen:** typed-core

### Q-T-BEH-8 — Cuando se liberan las fabricas de una cadena diferida mientras se evalua

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** crates/rakka-actor-typed/src/interpreter.rs (start y canonicalize son bucles, #910); la base 1d509593 conservaba todas las fabricas hasta el final de la recursion y las liberaba al volver; Pekko no tiene un contrato equivalente: la liberacion corresponde al recolector de basura de la JVM. Ninguna API publica construye todavia un Behavior con capturas.
- **Alternativas:** (a) lo que hace #910: start libera una fabrica antes de ejecutar la siguiente; canonicalize conserva solo el Behavior anterior, no toda la cadena; un panic del Drop de una fabrica abandona la evaluacion antes de ejecutar la siguiente; un panic de una fabrica solo desenrolla el Behavior actual y su predecesor; (b) conservar todas las fabricas hasta terminar la evaluacion (un Vec de Behaviors): la evaluacion no consume pila, pero la memoria crece con la cadena y liberar una cadena de Behaviors con capturas sigue sujeto al slice de liberacion.
- **Recomendación:** Recomendacion: (a). Decidir antes de publicar setup. Fuera de alcance: el trampolin de liberacion (A4-S-22a-2) y un presupuesto de inicializacion.
- **Filas afectadas:** AT-BEH-011
- **Unidades afectadas:** BEH
- **Origen:** typed-core

### Q-T-BEH-9 — Semántica de destrucción de Behavior segura para la pila (stack-safe behavior destruction semantics)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** PR #911 (a3e6ea2c, sin integrar): crates/rakka-actor-typed/src/release.rs, impl Drop de Behavior y stack_safety_tests.rs. Base 1dd08011: Behavior no tiene Drop propio y sus capturas se destruyen por recursión, así que una cadena profunda desborda la pila y termina el proceso. Pekko no tiene un contrato equivalente: libera el recolector de basura, y lo que un actor debe cerrar se cierra con PostStop (actor-typed/src/main/scala/org/apache/pekko/actor/typed/MessageAndSignals.scala:54-63). Ninguna API pública construye todavía un Behavior con capturas. Hallazgos MA-1 (D1 a D5) e in-3 (D6) de la revisión independiente de #911.
- **Alternativas:** (a) lo que hace #911, una cola de liberación por hilo, con seis diferencias que se deciden una por una (detalle en docs/owner-batch-02.md, sección Q-T-BEH-9): D1 un Behavior soltado dentro de un Drop del usuario se destruye cuando ese Drop retorna; D2 los Behaviors capturados se destruyen después de las demás capturas; D3 los panics se difieren, sale el primero y los demás se suprimen; D4 el payload secundario de un payload patológico se fuga a propósito; D5 un Drop del usuario que suelta un Behavior y espera sus recursos puede quedar en deadlock; D6 una destrucción que crea Behaviors sin fin no termina nunca, en vez de desbordar la pila / (b) como (a), pero suprimiendo todos los panics, como hace el precedente de Classic (crates/rakka-actor/src/actor/failure.rs, impl Drop de Inner): sólo cambia D3 / (c) conservar la destrucción recursiva de la base: ninguna de las seis diferencias, pero la profundidad de la cadena sigue terminando el proceso.
- **Recomendación:** El autor de #911 propone (a) para D1 a D4. D5 no tiene recomendación: es una limitación abierta, ni resuelta ni inofensiva, y #911 no la prueba. D6 tampoco tiene recomendación: ser seguro para la pila no garantiza terminar ni acotar recursos. Registrar no ratifica: los seis puntos necesitan respuesta del Owner antes de exponer setup o receive. Fuera de alcance: Q-T-BEH-8 (evaluación) y el presupuesto de inicialización.
- **Filas afectadas:** AT-BEH-007; AT-BEH-008.1; AT-BEH-011
- **Unidades afectadas:** BEH
- **Origen:** typed-core

### Q-T-CTX-1 — messageAdapter: coincidencia por tipo exacto y comportamiento de watch/ask sobre el ref adaptador (FunctionRef)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ActorContextImpl.scala:306-331 (isAssignableFrom y orden inverso de registro; ver tambien actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorAdapter.scala:182-196); actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/MessageAdapterSpec.scala:117-209.
- **Alternativas:** (a) coincidencia por TypeId exacto, uno por TypeId, mas reciente primero; (b) emular subtipado con una funcion de coincidencia fn(&dyn Any)->bool; en ambos: decidir si el ref adaptador es watchable.
- **Recomendación:** Clasificacion: representacion que conserva el contrato (con divergencia en subtipado). Consecuencia observable: el match por subclase desaparece; un adaptador registrado para un supertipo no recibe subtipos. Bloquea AT-CTX-011; no bloquea ask/pipeToSelf. | Recomendacion previa: (a); documentar que el match por subclase no existe; el watch sobre el adaptador replica el comportamiento de FunctionRef solo si Q-X-8 elige la opcion (a) (capa clasica).
- **Filas afectadas:** AT-CTX-011; AT-CTX-018
- **Unidades afectadas:** CTX
- **Origen:** typed-core

### Q-T-CTX-2 — Chequeo de hilo del ActorContext: reemplazar ActorThreadSpec por garantias de compilacion

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ActorContextImpl.scala:338-376; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/ActorThreadSpec.scala:50-277.
- **Alternativas:** (a) ActorContext<'a> solo existe como &mut en el handler, no es Send/'static y tests trybuild; (b) mantener chequeo en runtime con el mismo texto de error.
- **Recomendación:** Clasificacion: arquitectura. Consecuencia observable: los 9 casos de ActorThreadSpec dejan de ser errores en runtime y pasan a no compilar. No bloquea semantica del contexto. | Recomendacion previa: (a). Mantener en el handoff una tabla de los 9 casos de ActorThreadSpec y como cada uno se vuelve compile-fail o no aplica.
- **Filas afectadas:** AT-CTX-016; AT-BEH-010
- **Unidades afectadas:** CTX; BEH
- **Origen:** typed-core

### Q-T-CTX-3 — Errores de uso del contexto (IllegalArgument/IllegalState): Result vs panic

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorContextAdapter.scala:77-104 (stop de no-hijo/self), actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala:125-131 (watch/watchWith), actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorRefFactoryAdapter.scala:27 (despliegue remoto).
- **Alternativas:** (a) Result<_, ContextError> con variantes NotAChild, StopSelf, WatchConflict{previous,new}, SpawnError; (b) panic con los mismos textos; (c) hibrido: Result para spawn/stop, panic para violaciones de contrato.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Consecuencia observable: Result frente a excepcion; el texto del error se conserva. Bloquea la firma de spawn/stop/watch/watchWith (AT-CTX-002/004/005/006); la logica avanza. | Recomendacion previa: (a) conservando los textos de error como Display (ver Contratos AT-CTX-004/005).
- **Filas afectadas:** AT-CTX-002; AT-CTX-004; AT-CTX-005; AT-CTX-006
- **Unidades afectadas:** CTX
- **Origen:** typed-core

### Q-T-CTX-4 — Puente al contexto clasico (toClassic/actorOf) y su error cuando el contexto no es adaptado

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorContextAdapter.scala:26-42 (UnsupportedOperationException); actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/adapter/package.scala:142-152; contrato AT-CTX-017.
- **Alternativas:** (a) con capa clasica (Q-X-8): to_classic() -> Result/Option y actor_of; (b) diseño nativo: no exponer el puente y omitir la fila; (c) puente solo en un modulo de compatibilidad opcional.
- **Recomendación:** Clasificacion: arquitectura (depende de Q-X-8). Recomendacion: seguir Q-X-8; (a) si hay capa clasica, devolviendo Result en lugar de lanzar. Consecuencia observable: sin capa clasica el actor typed no puede crear hijos clasicos. Bloquea la ejecutabilidad de AT-CTX-017 y AT-SUP-020/021; el contrato esta cerrado y el resto de CTX avanza.
- **Filas afectadas:** AT-CTX-017; AT-SUP-020
- **Unidades afectadas:** CTX; SUP
- **Origen:** typed-core

### Q-T-DLV-1 — Alcance de delivery y descomposicion antes de implementar

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/delivery/ProducerController.scala:66-71; DS (specs 2673 lineas sin leer) | Cierre documental 2026-10-31: Resuelta la parte de alcance por lectura de ProducerControllerImpl (855 lineas), ConsumerControllerImpl (743), WorkPullingProducerControllerImpl (704) y de los 10 specs de delivery (ProducerControllerSpec, ConsumerControllerSpec, DurableProducerControllerSpec, WorkPullingSpec, DurableWorkPullingSpec, ReliableDeliverySpec, ReliableDeliveryRandomSpec, DurableProducerQueueSpec y los Test*): AT-DLV-001/002/003/005 se descomponen en AT-DLV-001.1-6, 002.1-7, 003.1-6 y 005.1-3, todas con aserciones citadas. Los variantes con `send` propio (Cluster Sharding) quedan fuera de alcance (Q-X-10).
- **Alternativas:** (a) solo variante local con cola en memoria (como indica el inventario) y descomponer DLV-001/002/003 tras leer implementacion; (b) ademas DurableProducerQueue en memoria
- **Recomendación:** [Exclusion de alcance acotada + arquitectura] (a) variante local con cola en memoria + (b) cola durable en memoria de referencia (Q-T-DLV-2). Consecuencias observables: ProducerController/ConsumerController/WorkPulling locales con identica secuencia de mensajes internos (Request/Resend/Ack/SequencedMessage); sin Sharding ni persistencia real. Bloquea: nada para la especificacion (todas las filas DLV salvo 005.* estan extraidas); AT-DLV-005.* y 001.6/003.6 dependen de Q-T-SER-1/Q-T-DLV-2 para impl. Puede avanzar: AT-DLV-001.1-5, 002.1-7, 003.1-5. [Recomendacion previa: (a)+(b) opcional; fila sigue listed hasta leer las implementaciones]
- **Filas afectadas:** AT-DLV-001;AT-DLV-002;AT-DLV-003;AT-DLV-005
- **Unidades afectadas:** DLV
- **Origen:** typed-extended

### Q-T-DLV-2 — Implementacion durable del DurableProducerQueue

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/delivery/ProducerController.scala:66-71; actor-typed/src/main/scala/org/apache/pekko/actor/typed/delivery/DurableProducerQueue.scala:41-80 | Cierre documental 2026-10-31: DurableProducerQueue.scala:41-246 (leido completo) define el protocolo y las funciones puras de State; la cola real (EventSourcedProducerQueue) esta en pekko-persistence-typed, fuera de estos modulos (Q-X-10); TestDurableProducerQueue.scala:25-111 es la referencia en memoria usada por los specs y encarna el contrato que el ProducerController espera (carga con limpieza de chunks, re-ack ante duplicado, silencio ante seqNr inesperado).
- **Alternativas:** (a) solo el trait; (b) cola en memoria de referencia (para tests); (c) persistir con storage propio
- **Recomendación:** [Arquitectura / exclusion acotada] (b) cola en memoria de referencia equivalente a TestDurableProducerQueue, mas el protocolo. Consecuencias observables: no hay durabilidad real tras reinicio del proceso; el protocolo y los reintentos son verificables. Bloquea: AT-DLV-001.6, 003.6, 005.3 y 004 (implementacion) si el Owner exige persistencia real. Puede avanzar: AT-DLV-004 (State puro) y toda la parte sin durable. [Recomendacion previa: (b): permite validar el protocolo; la durable real es persistence-typed (OUT)]
- **Filas afectadas:** AT-DLV-004;AT-DLV-001.6;AT-DLV-003.6;AT-DLV-005.3
- **Unidades afectadas:** DLV
- **Origen:** typed-extended

### Q-T-DLV-3 — Equivalente del flight recorder JFR

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ActorFlightRecorder.scala; scala-jdk-9/jfr/Events.scala | Cierre documental 2026-10-31: Leidos ActorFlightRecorder.scala (111), Events.scala (21 eventos), JFRActorFlightRecorder.scala y FlightRecorderLoader.scala; ningun test lo referencia (AT-DLV-007 A1).
- **Alternativas:** (a) eventos tracing con los mismos nombres; (b) no portar (propuesta de exclusion, requiere autorizacion)
- **Recomendación:** [Representacion / exclusion de alcance si (b)] (a) eventos tracing con los mismos nombres tras una feature opcional. Consecuencias observables: telemetria equivalente en tracing, sin JFR. Bloquea: nada. Puede avanzar: toda DLV (el recorder es pasivo). [Recomendacion previa: (a)]
- **Filas afectadas:** AT-DLV-007
- **Unidades afectadas:** DLV
- **Origen:** typed-extended

### Q-T-DLV-4 — Tiempo y semillas en la validacion de delivery (reloj real y aleatoriedad del original)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Los specs de delivery dependen de tiempo real (resend-first 1 s, expectNoMessage(1.1 s), resend-interval-min 1 s, ConsumerControllerSpec:185-217, ProducerControllerSpec:47-72) y de semillas `System.currentTimeMillis()` (ReliableDeliveryRandomSpec:155-169, 171-201, 203-216); WorkPulling elige workers con ThreadLocalRandom (WorkPullingProducerControllerImpl.scala:409).
- **Alternativas:** (a) portar las pruebas con tiempo controlado (ManualTime de AT-TK-007) y semilla fija registrada; (b) portarlas con tiempo real y tolerancias; (c) solo tiempo real en el diferencial con el jar
- **Recomendación:** [Arquitectura de validacion] (a): determinismo sin cambiar el contrato (intervalos y factores son configuracion). Consecuencias observables: ninguna en el producto; cambia como se valida. Bloquea: nada; condiciona la validacion de AT-DLV-001.3, 002.3, 002.4, 002.6. Puede avanzar: todo lo demas.
- **Filas afectadas:** AT-DLV-001.3;AT-DLV-002.3;AT-DLV-002.4;AT-DLV-002.5;AT-DLV-002.6;AT-DLV-003.2
- **Unidades afectadas:** DLV
- **Origen:** typed-extended

### Q-T-DSP-1 — Orden de resolucion de Props: ultimo agregado gana

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/Props.scala:75-113; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/PropsSpec.scala:21-30 | Cierre documental 2026-10-31: Props.scala:75-113 (`withNext` antepone) y PropsSpec:21-30 afirman que gana el ultimo agregado; ActorTags aplica solo el primero de la cadena (PropsAdapter.scala:53).
- **Alternativas:** (a) conservar lista con anteposicion; (b) builder con primer-gana
- **Recomendación:** [Representacion que conserva el contrato] (a). Consecuencias observables: orden de resolucion de Props identico. Bloquea: nada. Puede avanzar: AT-DSP-001/002/003/004. [Recomendacion previa: (a): lo afirma el spec]
- **Filas afectadas:** AT-DSP-001;AT-DSP-004
- **Unidades afectadas:** DSP
- **Origen:** typed-extended

### Q-T-DSP-2 — Mapeo de DispatcherSelector a ejecutores de Rust (hilos vs tareas tokio)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/DispatcherSelectorSpec.scala:67-135
- **Alternativas:** (a) nombre de runtime/pool; (b) hilo dedicado por actor
- **Recomendación:** [Arquitectura; depende de Q-X-4] El unico contrato independiente del runtime es la existencia de fromConfig/sameAsParent/blocking y el nombre de los hilos del dispatcher (afirmado por DispatcherSelectorSpec:67-134 como prefijo "DispatcherSelectorSpec-ping-pong-dispatcher"). Consecuencias observables: los nombres de hilo/pool pueden diferir; se conserva "el actor corre en el ejecutor elegido". Bloquea: AT-DSP-002/005 impl hasta Q-X-4. Puede avanzar: contratos. [Recomendacion previa: depende de Q-X-4; aqui solo se fija que fromConfig/sameAsParent/blocking existan]
- **Filas afectadas:** AT-DSP-002
- **Unidades afectadas:** DSP
- **Origen:** typed-extended

### Q-T-DSP-3 — Semantica de mailbox acotado lleno (dead letters) y default single-consumer

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/MailboxSelectorSpec.scala:75-95
- **Alternativas:** (a) dead letters con evento; (b) backpressure
- **Recomendación:** [Divergencia funcional evitada: paridad] (a). Consecuencias observables: mailbox acotado lleno envia a dead letters (MailboxSelectorSpec:75-95). Bloquea: AT-DSP-003 impl hasta Q-X-4 (modelo de mailbox). Puede avanzar: contrato. [Recomendacion previa: (a): paridad con Pekko]
- **Filas afectadas:** AT-DSP-003
- **Unidades afectadas:** DSP
- **Origen:** typed-extended

### Q-T-EVT-1 — Tres caminos distintos para publicar Dropped (classic eventStream, typed EventStream.Publish, deadLetters)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:120-124; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/routing/GroupRouterImpl.scala:99-102; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/pubsub/TopicImpl.scala:96; actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:736-743 | Cierre documental 2026-10-31: Resuelta por lectura la parte factual: Supervision.scala:120-124 publica Dropped en el eventStream CLASICO; GroupRouterImpl.scala:99-102 publica EventStream.Publish(Dropped) TIPADO; TopicImpl.scala:96 envia `deadLetters ! Dropped(..)`, y DeadLetterActorRef.! (ActorRef.scala:736-743) envuelve cualquier mensaje que no sea DeadLetter como DeadLetter(msg, ..) y lo publica: los suscriptores de Dropped (p. ej. createDroppedMessageProbe, ActorTestKit.scala:306-308) NO ven el descarte de Topic; los de DeadLetter ven DeadLetter(Dropped(..)). Sin spec que lo afirme para Topic.
- **Alternativas:** (a) un unico publish_dropped al event stream (Topic cambia de DeadLetter(Dropped) a Dropped); (b) preservar los tres caminos; (c) unificar y pedir al oraculo confirmar el efecto en Topic
- **Recomendación:** [Incertidumbre resuelta leyendo la fuente; queda una divergencia a decidir] La recomendacion ya no es "(c) validar con jar": el efecto esta determinado. Opciones: (b) preservar los tres caminos (paridad exacta, DeadLetter(Dropped) para Topic) o (a) unificar (suscriptores de Dropped veran tambien los descartes de Topic). Recomendacion: (b) por paridad; (a) solo si el Owner prefiere coherencia. Consecuencias observables: quien se suscriba a Dropped o a DeadLetter ve cosas distintas segun el origen. Bloquea: cierre de AT-EVT-004, AT-PS-001.2, AT-RT-004. Puede avanzar: AT-EVT-001..003 y el resto de AT-PS. [Recomendacion previa: (c): validar con jar oficial y decidir; observable para suscriptores de DeadLetter/Dropped]
- **Filas afectadas:** AT-EVT-004;AT-PS-001.2;AT-RT-004
- **Unidades afectadas:** EVT;PS;RT
- **Origen:** typed-extended

### Q-T-EXT-1 — Politica "skip" en extensions cuando la clase no resuelve

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ExtensionsImpl.scala:56-65; actor-typed/src/main/scala/org/apache/pekko/actor/typed/ExtensionsSpec (no afirma el skip) | Cierre documental 2026-10-31: Resuelta por lectura (ExtensionsImpl.scala:39-66): `loadExtensionsFor(key, throwOnLoadFail)`: en `pekko.actor.typed.library-extensions` (throwOnLoadFail = true) una clase que no carga o no es ExtensionId lanza RuntimeException (`[<fqcn>] is not an ExtensionId` / `While trying to load extension [<fqcn>]`); en `pekko.actor.typed.extensions` (false) se registra error y se omite ("skipping..."); un fallo de CREACION de la extension hace fallar el arranque en ambos. ExtensionsSpec:136-153 afirma el fallo de creacion, no el skip.
- **Alternativas:** (a) conservar log+skip para nombres no resolubles; (b) fallar siempre
- **Recomendación:** [Incertidumbre resuelta leyendo la fuente + representacion] (a) conservar la politica por clave: `extensions` = log+skip y `library-extensions` = fallo (registro de fabricas por nombre, Q-X-2). Consecuencias observables: un nombre no resoluble en `extensions` no impide arrancar; en `library-extensions` si. Bloquea: nada. Puede avanzar: AT-EXT-002.1/002.2 con caracterizacion del skip. [Recomendacion previa: (a): paridad con el codigo; sin spec que lo afirme]
- **Filas afectadas:** AT-EXT-002.2
- **Unidades afectadas:** EXT
- **Origen:** typed-extended

### Q-T-EXT-2 — Identidad de ExtensionId por referencia en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/Extensions.scala:131; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/ExtensionsSpec.scala:155-163
- **Alternativas:** (a) puntero (Arc ptr_eq) / direccion de static; (b) TypeId + id numerico explicito
- **Recomendación:** [Representacion] (a) identidad por puntero/direccion de static. Consecuencias observables: dos ExtensionId distintos con igual tipo son extensiones distintas (como en Pekko, ExtensionsSpec:155-163). Bloquea: nada. Puede avanzar: AT-EXT-001.*. [Recomendacion previa: (a)]
- **Filas afectadas:** AT-EXT-001.1;AT-EXT-001.3
- **Unidades afectadas:** EXT
- **Origen:** typed-extended

### Q-T-EXT-3 — Relanzar la misma excepcion en cada acceso tras un fallo de creacion

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ExtensionsImpl.scala:110-114,134 | Cierre documental 2026-10-31: Resuelta por lectura (ExtensionsImpl.scala:110-114,134): el fallo de creacion se guarda en el mapa de instancias y se relanza la MISMA excepcion en cada acceso posterior; el Scaladoc lo documenta.
- **Alternativas:** (a) error cacheado clonable; (b) reintentar en cada acceso
- **Recomendación:** [Incertidumbre resuelta leyendo la fuente] (a) error cacheado clonable; no requiere al Owner salvo que se quiera reintentar (b). Consecuencias observables: segundo acceso falla con el mismo error. Bloquea: nada. Puede avanzar: AT-EXT-001.2. [Recomendacion previa: (a): lo dicen el codigo y el Scaladoc; el test solo comprueba que el sistema no arranca]
- **Filas afectadas:** AT-EXT-001.2
- **Unidades afectadas:** EXT
- **Origen:** typed-extended

### Q-T-JAPI-1 — Fachada javadsl en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/javadsl/*.scala (2353 lineas); actor-typed-tests/src/test/java | Cierre documental 2026-10-31: Leida la fachada javadsl (12 archivos) y los 13 tests Java: la mayor parte delega en scaladsl/BehaviorImpl (AT-JAPI-001.1, 005.1, 006.2-006.5, evidencia de delegacion con lineas); comportamiento propio de la fachada: senal total de receive(m,s), normalizacion de null en withMdc, cache de createReceive en AbstractBehavior, ReceiveBuilder mutable frente a BehaviorBuilder inmutable, convencion (res, ex) de ask/pipeToSelf, boxing de messageAdapter(Class) y startPeriodicTimer = fixed delay. Varios tests Java no afirman nada (ActorLoggingTest, ReceiveBuilderTest.testMutableCounter): ver hallazgos en AT-JAPI-001.1/001.3/002.2.
- **Alternativas:** (a) no portar: Rust tiene una API; las aserciones de scaladsl cubren la semantica (propuesta de exclusion, requiere autorizacion); (b) portar helpers equivalentes para usuarios que vengan de Java
- **Recomendación:** [Exclusion de alcance parcial + divergencia funcional a decidir] (a) no portar la ergonomia Java (Class/ClassTag, japi.function, Optional/CompletionStage/Duration java.time): la API Rust unica reutiliza las aserciones de scaladsl; el comportamiento propio de la fachada (defaults de senales, createReceive diferido, convenciones (res, ex), startPeriodicTimer) se decide en Q-T-JAPI-2 y se verifica como propiedad de la API Rust. Consecuencias observables: sin AbstractBehavior/ReceiveBuilder/BehaviorBuilder Java; las 18 filas JAPI siguen en alcance hasta que el Owner autorice la exclusion. Bloquea: impl de AT-JAPI-001.2, 002.1, 002.2, 003 y 004 (dependen de Q-T-JAPI-2). Puede avanzar: AT-JAPI-001.1, 005.1, 006.2-006.5 (alias de filas AT-*). [Recomendacion previa: (a) con autorizacion explicita; la fila sigue en alcance hasta entonces]
- **Filas afectadas:** AT-JAPI-001;AT-JAPI-002;AT-JAPI-003;AT-JAPI-004;AT-JAPI-005;AT-JAPI-006
- **Unidades afectadas:** JAPI
- **Origen:** typed-extended

### Q-T-JAPI-2 — Default ante MessageAdaptionFailure y otras senales no manejadas en los builders de la API Rust (tres defaults distintos en la fachada Java)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ActorAdapter.scala:220-229 ignora senales `unhandled`; ReceiveBuilder/AbstractBehavior (javadsl) relanzan la excepcion del adaptador (BehaviorImpl.unhandledSignal), BehaviorBuilder y AbstractMatchingBehavior no tienen manejador por defecto (el actor sobrevive) y Behaviors.receive(m, s) depende de la funcion de senales suministrada (AT-JAPI-001.2 A3, 002.2, 003, 004). Sin spec Java que lo afirme; el equivalente scaladsl esta afirmado por AdaptationFailureSpec:75-129 (AT-ADP-006.1 A5).
- **Alternativas:** (a) un unico default (relanzar la excepcion del adaptador, como scaladsl y ReceiveBuilder) en todos los builders Rust; (b) reproducir los tres defaults de la fachada Java; (c) default configurable por builder
- **Recomendación:** [Divergencia funcional] (a): coherente con scaladsl, que es lo que afirman los specs. Consecuencias observables: con (a) un actor construido con el equivalente de BehaviorBuilder/AbstractMatchingBehavior que reciba una MessageAdaptionFailure falla en lugar de sobrevivir (difiere de Pekko Java). Bloquea: impl de AT-JAPI-001.2, 002.1, 002.2, 003 y 004. Puede avanzar: el resto de JAPI y toda la API Rust de scaladsl.
- **Filas afectadas:** AT-JAPI-001.2;AT-JAPI-002.1;AT-JAPI-002.2;AT-JAPI-003;AT-JAPI-004
- **Unidades afectadas:** JAPI
- **Origen:** typed-extended

### Q-T-LOG-1 — Fachada de logging: tracing vs log+kv, y nombres de clave MDC

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ActorMdc.scala:24-27; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/ActorContextImpl.scala:160-188; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/ActorLoggingSpec.scala:76-129 | Cierre documental 2026-10-31: ActorMdc.scala:24-27; ActorContextImpl.scala:44-90,173-201; ActorLoggingSpec:270-289,338-529 afirman las claves exactas pekkoSource/sourceActorSystem/pekkoAddress/pekkoTags y el aislamiento por mensaje.
- **Alternativas:** (a) tracing con span por mensaje y campos pekko_*; (b) log + kv; (c) trait propio con backend enchufable
- **Recomendación:** [Representacion que conserva el contrato] (a) tracing con span por mensaje y campos pekko_*; mantener los nombres camelCase como alias para comparaciones diferenciales. Consecuencias observables: los consumidores ven los mismos valores bajo campos de span; el MDC thread-local no se hereda por tareas lanzadas desde el actor (diferencia aceptada). Bloquea: cierre de impl de AT-LOG-001/002, AT-DSP-004 y la captura de AT-TK-006. Puede avanzar: contratos (ya extraidos). [Recomendacion previa: (a); mantener los nombres camelCase de Pekko como claves opcionales para compatibilidad de dashboards]
- **Filas afectadas:** AT-LOG-001;AT-LOG-002;AT-LOG-005;AT-DSP-004;AT-TK-006
- **Unidades afectadas:** LOG;DSP;TK
- **Origen:** typed-extended

### Q-T-LOG-2 — Deteccion del nombre del logger por stack (JVM-only)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/LoggerClass.scala:24-60; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/scaladsl/ActorLoggingSpec.scala:131-173 | Cierre documental 2026-10-31: LoggerClass.scala:24-60 recorre el stack para hallar la primera clase fuera de Behavior/Behaviors; ActorLoggingSpec:131-173 afirma el nombre de la clase que llama.
- **Alternativas:** (a) nombre = type_name del Behavior/AbstractBehavior mas externo; (b) obligatorio set_logger_name; (c) module_path! del call site
- **Recomendación:** [Representacion] (a)+(c): type_name del Behavior mas externo o module_path del call site. Consecuencias observables: el nombre del logger por defecto es el del modulo/tipo donde se definio el comportamiento (mismo efecto observable, otro formato); la detección por stack no se porta. Bloquea: nada. Puede avanzar: AT-LOG-001. [Recomendacion previa: (a)+(c): conserva el efecto observable "nombre = donde se definio el comportamiento"]
- **Filas afectadas:** AT-LOG-001
- **Unidades afectadas:** LOG
- **Origen:** typed-extended

### Q-T-LOG-3 — pekko.use-slf4j / Slf4jLogger como configuracion en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/resources/reference.conf:56-68; actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:335-370 | Cierre documental 2026-10-31: Settings.amendSlf4jConfig (ActorSystem.scala:335-370) y ActorLoggingSpec:298-336 afirman la reescritura de pekko.loggers/logging-filter.
- **Alternativas:** (a) aceptar la clave y mapearla a "activar subscriber de tracing"; (b) ignorarla; (c) excluir (propuesta de exclusion, requiere autorizacion del Owner)
- **Recomendación:** [Exclusion de alcance parcial / representacion] (a) aceptar la clave y mapearla a "activar subscriber de tracing". Consecuencias observables: la clave se acepta; no hay Slf4jLogger. Bloquea: AT-LOG-003 (depende de Q-X-7). Puede avanzar: el resto de LOG. [Recomendacion previa: (a)]
- **Filas afectadas:** AT-LOG-003
- **Unidades afectadas:** LOG
- **Origen:** typed-extended

### Q-T-LOG-4 — LoggerOps (Scala 2) subsumido por macros de tracing

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/package.scala:30-120 | Cierre documental 2026-10-31: Leidos package.scala:30-397 (20 metodos, todos delegan en SLF4J) y LoggerOpsSpec:37-86 (solo info2/infoN, afirma el mensaje renderizado).
- **Alternativas:** (a) no portar: las macros de tracing resuelven el problema de varargs; (b) portar helpers equivalentes
- **Recomendación:** [Exclusion de alcance con subsuncion] (a) no portar: las macros de tracing resuelven la ambiguedad. Consecuencias observables: se pierde la API simbolica (info2/infoN...), el texto emitido es el mismo. Bloquea: nada. Puede avanzar: AT-LOG-004 como verificacion del mensaje renderizado. La exclusion requiere autorizacion explicita del Owner. [Recomendacion previa: (a): propuesta de que no haga falta equivalente; la fila sigue en alcance hasta que el Owner decida]
- **Filas afectadas:** AT-LOG-004
- **Unidades afectadas:** LOG
- **Origen:** typed-extended

### Q-T-RCP-1 — Igualdad de ServiceKey: (id, nombre de clase JVM) vs (id, TypeId de Rust)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/receptionist/ServiceKey.scala:41-43; actor-typed/src/main/scala/org/apache/pekko/actor/typed/receptionist/Receptionist.scala:41-48 | Cierre documental 2026-10-31: ServiceKey.scala:41-43 compara (id, typeName JVM) y el serializador usa el nombre de clase (ServiceKeySerializer.scala:30-43). Sin spec que ejercite claves genericas con igual borrado.
- **Alternativas:** (a) (id,TypeId) de Rust: distingue Vec<i32> de Vec<String>; (b) (id,type_name) imitando typeName; (c) solo id con chequeo en runtime
- **Recomendación:** [Divergencia funcional controlada] (a) (id, TypeId de Rust). Consecuencias observables: dos claves con el mismo id y tipos distintos nunca colisionan (en Pekko podian colisionar si el borrado de tipo coincidia) y el manifest de ServiceKey en el cable difiere (ver Q-T-SER-2). Bloquea: cierre de AT-RCP-002/005.3 y AT-SER-002. Puede avanzar: Register/Find/Subscribe con claves de tipo no generico. [Recomendacion previa: (a): mas seguro; difiere de Pekko en claves con genericos del mismo borrado (no afirmado por tests)]
- **Filas afectadas:** AT-RCP-002;AT-RCP-005.3;AT-SER-002
- **Unidades afectadas:** RCP;SER
- **Origen:** typed-extended

### Q-T-RCP-2 — Punto de extension del receptionist de cluster

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/receptionist/ReceptionistImpl.scala:27-50; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/receptionist/LocalReceptionist.scala:28-36
- **Alternativas:** (a) trait ReceptionistBehaviorProvider y registro explicito; (b) sin extension point (solo local)
- **Recomendación:** [Arquitectura] (a) trait ReceptionistBehaviorProvider con registro explicito. Consecuencias observables: ninguna con el receptionist local; el de cluster queda fuera (Q-X-10). Bloquea: nada. Puede avanzar: AT-RCP-003..008 con LocalReceptionist. [Recomendacion previa: (a): costo bajo; cluster-typed queda fuera del modulo]
- **Filas afectadas:** AT-RCP-001
- **Unidades afectadas:** RCP
- **Origen:** typed-extended

### Q-T-RCP-3 — Deregister de clave no registrada con actor que tiene otras claves notifica Listing sin cambios y responde Deregistered

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/receptionist/LocalReceptionist.scala:195-218 (sin spec) | Cierre documental 2026-10-31: Resuelta por lectura (LocalReceptionist.scala:195-218, leido completo): Deregister de un actor sin ningun servicio registrado no responde ni notifica (197-199); Deregister de una clave no registrada de un actor que tiene otras claves SI responde Deregistered y notifica un Listing sin cambios (205-216); Register repetido tambien notifica de nuevo (185-193). Sin spec que lo afirme (LocalReceptionistSpec:91-143 solo cubre desregistros efectivos).
- **Alternativas:** (a) conservar; (b) no notificar cuando el estado no cambia
- **Recomendación:** [Incertidumbre resuelta leyendo la fuente: el comportamiento es el descrito] Se conserva por paridad ((a)); solo requiere al Owner si se quisiera divergir de Pekko con (b) "no notificar cuando no cambia". Consecuencias observables: los suscriptores reciben Listings repetidos identicos. Bloquea: nada. Puede avanzar: AT-RCP-003/004/005.2 con caracterizacion de estos casos. [Recomendacion previa: (a) por paridad; tambien Register repetido notifica de nuevo]
- **Filas afectadas:** AT-RCP-003;AT-RCP-004;AT-RCP-005.2
- **Unidades afectadas:** RCP
- **Origen:** typed-extended

### Q-T-RT-1 — Hashing consistente byte-compatible con Pekko

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/routing/RoutingLogic.scala:101-122 (usa pekko.routing.ConsistentHash de classic) | Cierre documental 2026-10-31: RoutingLogic.scala:101-122 usa pekko.routing.ConsistentHash (clasico, AC): RoutingLogicSpec:163-234 solo afirma consistencia (mismo routee para la misma clave, estable al cambiar el conjunto), no los nodos concretos elegidos.
- **Alternativas:** (a) portar ConsistentHash identico (MurmurHash/rehash) para igualar nodos elegidos; (b) algoritmo propio con las mismas garantias (estabilidad), sin compatibilidad
- **Recomendación:** [Divergencia funcional controlada] (b) algoritmo propio con las mismas garantias. Consecuencias observables: el routee concreto elegido para una clave puede diferir del de Pekko (los specs no lo afirman); ninguna perdida de garantia afirmada. Bloquea: nada para impl; el oraculo no podra comparar nodos elegidos si se elige (b). Puede avanzar: AT-RT-002.3 con las aserciones A1-A4. [Recomendacion previa: (b) salvo que se requiera interoperar con cluster Pekko (fuera del modulo)]
- **Filas afectadas:** AT-RT-002.3
- **Unidades afectadas:** RT
- **Origen:** typed-extended

### Q-T-RT-2 — Comportamiento de selectRoutee sin routees (NPE/AIOOBE/IllegalArgument/IllegalState segun logica)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/routing/RoutingLogic.scala:54-62,91-93,109 | Cierre documental 2026-10-31: Resuelta por lectura (RoutingLogic.scala:50-122): round robin sin routeesUpdated previo falla por NPE (currentRoutees == null) y con arreglo vacio por ArrayIndexOutOfBounds; random con arreglo vacio lanza IllegalArgumentException (nextInt(0)); consistent hashing lanza IllegalStateException "Can't get node for [k] from an empty node ring" (afirmado, RoutingLogicSpec:170-178). Los routers nunca llaman selectRoutee sin routees (GroupRouterImpl:54-63 y PoolRouterImpl:54-60 lo evitan), por lo que los dos primeros casos son inalcanzables desde la API publica.
- **Alternativas:** (a) Option/Result uniforme; (b) panic con el mismo texto solo para hashing
- **Recomendación:** [Incertidumbre resuelta leyendo la fuente + representacion] (a) Option/Result uniforme en la logica; el unico error contractual es el de hashing (IllegalStateException con texto fijo). Consecuencias observables: ninguna por la API publica. Bloquea: nada. Puede avanzar: AT-RT-002.1-3. [Recomendacion previa: (a): solo el caso de hashing esta afirmado por spec]
- **Filas afectadas:** AT-RT-002.1;AT-RT-002.2;AT-RT-002.3
- **Unidades afectadas:** RT
- **Origen:** typed-extended

### Q-T-RT-3 — Reuso del Behavior de routees y orden de entrega del broadcast

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/routing/PoolRouterImpl.scala:86-90,99-101
- **Alternativas:** (a) Behavior Clone/Arc<dyn Fn> (AT-BEH-023, decision del grupo BEH); (b) factory explicito por routee
- **Recomendación:** [Arquitectura; depende de AT-BEH-023] (a) Behavior: Clone. Consecuencias observables: los routees comparten la definicion del Behavior; el broadcast sigue el orden de ctx.children (no contractual). Bloquea: AT-RT-001/003/004/005 hasta cerrar Q-T-BEH-1 (grupo BEH). Puede avanzar: RoutingLogic puro (AT-RT-002.*). [Recomendacion previa: (a), consistente con la decision de AT-BEH-023]
- **Filas afectadas:** AT-RT-001;AT-RT-003;AT-RT-004;AT-RT-005
- **Unidades afectadas:** RT
- **Origen:** typed-extended

### Q-T-SER-1 — Estrategia de serializacion de mensajes y refs en un runtime local

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/MiscMessageSerializer.scala:28-55; actor-typed/src/main/resources/reference.conf:38-53 | Cierre documental 2026-10-31: Necesidad concreta leida: chunking (ProducerControllerImpl.scala:352-375 serializa con findSerializerFor/manifest; ConsumerControllerImpl.scala:535-549 deserializa) y SerializationTestKit; los specs usan un TestSerializer propio (TestConsumer.scala del spec, id 787878).
- **Alternativas:** (a) trait Serializer con registro por tipo y los dos serializadores internos; (b) solo serde sin registro; (c) no portar mientras no haya remoting/chunking
- **Recomendación:** [Arquitectura / divergencia funcional] (a) minimo: trait de serializacion registrado por tipo con id y manifest. Consecuencias observables: con Rust local el chunking solo tiene sentido con un serializador registrado; sin el, chunk-large-messages > 0 no puede funcionar. Bloquea: AT-DLV-005.1-3 (impl), AT-SER-001/002 (impl) y AT-TK-009 (SerializationTestKit). Puede avanzar: el resto de DLV y la especificacion de 005.*. [Recomendacion previa: (a) minimo, necesario para chunking de delivery y SerializationTestKit; depende de AC-SER]
- **Filas afectadas:** AT-SER-001;AT-SER-002;AT-DLV-005;AT-TK-009
- **Unidades afectadas:** SER;DLV;TK
- **Origen:** typed-extended

### Q-T-SER-2 — Formato de ServiceKey en el cable (manifest = nombre de clase JVM)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/receptionist/ServiceKeySerializer.scala:30-43
- **Alternativas:** (a) conservar manifest=type_name Rust (no interoperable con JVM); (b) formato propio
- **Recomendación:** [Divergencia funcional controlada] (a) manifest = nombre de tipo Rust, no interoperable con JVM. Consecuencias observables: ServiceKey serializada por un nodo Rust no se lee en Pekko JVM. Bloquea: AT-SER-002 impl. Puede avanzar: contrato. [Recomendacion previa: (a)]
- **Filas afectadas:** AT-SER-002
- **Unidades afectadas:** SER
- **Origen:** typed-extended

### Q-T-SER-3 — Serializacion Java de ActorRef (JVM-only)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/ActorRef.scala:60-112
- **Alternativas:** (a) no portar (propuesta de exclusion, requiere autorizacion); (b) equivalente serde con resolver global
- **Recomendación:** [Exclusion de alcance o divergencia; requiere Owner si (a)] (b) si Q-T-SER-1 elige (a). Consecuencias observables: una ActorRef (de)serializada fuera de contexto necesita un resolver global (currentSystem). Bloquea: AT-SER-003 impl. Puede avanzar: contrato. [Recomendacion previa: (b) si Q-T-SER-1 elige (a)]
- **Filas afectadas:** AT-SER-003
- **Unidades afectadas:** SER
- **Origen:** typed-extended

### Q-T-SIG-1 — Forma de Signal: enum no exhaustivo, ChildFailed como Terminated, igualdad asimetrica y senales internas

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/MessageAndSignals.scala:35-125: Terminated(r) == ChildFailed(r,c) es true y a la inversa false (lineas 90-93 vs 115-118); actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:198-203 y PoisonPill.scala:30-37 extienden Signal.
- **Alternativas:** (a) enum Signal #[non_exhaustive] con Terminated, ChildFailed{cause}, y variantes internas privadas; as_terminated() para tratar ambos igual; igualdad simetrica por ref; (b) reproducir la asimetria; (c) Signal como trait object abierto.
- **Recomendación:** Clasificacion: representacion que conserva el contrato (con divergencia en la igualdad). Consecuencia observable: si la igualdad deja de ser asimetrica, un patron `Terminated(r)` hecho con == coincide tambien con ChildFailed (en Pekko el match por tipo coincide con ambos solo porque ChildFailed extiende Terminated). Bloquea la API publica de Signal (AT-SIG-001/004/005); el resto avanza. | Recomendacion previa: (a) con igualdad simetrica documentada como divergencia; las senales internas no se exportan.
- **Filas afectadas:** AT-SIG-001; AT-SIG-004; AT-SIG-005; AT-SIG-008; AT-SUP-017
- **Unidades afectadas:** SIG; SUP
- **Origen:** typed-core

### Q-T-SPV-1 — Spawn[T] existencial y borrado de tipo

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/SpawnProtocol.scala:54-85
- **Alternativas:** (a) mensaje Spawn con Box<dyn Any> + downcast; (b) macro/closure generica con canal tipado por llamada; (c) SpawnProtocol especifico por tipo de hijo
- **Recomendación:** [Arquitectura / representacion] (b) si el API publico se mantiene. Consecuencias observables: el ref devuelto queda tipado por llamada; el nombre unico con sufijo "-1","-2" se conserva (SpawnProtocolSpec:89-111). Bloquea: nada para contratos. Puede avanzar: AT-SPV-001 en cuanto se fije el tipo de Spawn. [Recomendacion previa: (b) si el API publico se mantiene; difiere de Pekko en que el ref devuelto queda tipado por llamada]
- **Filas afectadas:** AT-SPV-001
- **Unidades afectadas:** SPV
- **Origen:** typed-extended

### Q-T-STASH-1 — Buffer interno de supervision que guarda mensajes y senales; UnstashException con Behavior en curso

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:210, 365-375 (StashBuffer[Any] con mensajes y senales); actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/StashBufferImpl.scala:187-244, 286-287.
- **Alternativas:** (a) tipo interno Input<M> = Msg(M) | Sig(Signal) para el StashBuffer del supervisor y error Unstash{cause, behavior}; (b) dos buffers separados.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Consecuencia observable: orden relativo de mensajes y senales preservado en el stash de restart. Bloquea AT-SUP-009/018 y AT-STASH-006 en el tipo interno; el stash publico avanza. | Recomendacion previa: (a) preservando el orden relativo de mensajes y senales.
- **Filas afectadas:** AT-SUP-009; AT-SUP-018; AT-STASH-006
- **Unidades afectadas:** SUP; STASH
- **Origen:** typed-core

### Q-T-SUP-1 — Selector de excepciones en supervise().on_failure: por tipo o por predicado

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:70-83, 146; actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala:82-94 (ClassTag.isAssignableFrom); actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:139-147, 448-490. El eje Err/panic lo decide Q-X-5.
- **Alternativas:** (a) on_failure::<E: Error + 'static>(strategy) con downcast_ref sobre el error dinamico; (b) on_failure_if(|e| bool, strategy); (c) ambos.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Consecuencia observable: seleccion de excepcion por tipo o predicado; depende de Q-X-5 (Err vs panic). Bloquea AT-SUP-002 y AT-SUP-011. | Recomendacion previa: (c). 'Throwable' por defecto equivale a un selector que acepta todo.
- **Filas afectadas:** AT-SUP-002; AT-SUP-011
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SUP-2 — Discrepancia doc/codigo en backoff: 'los mensajes se descartan' vs stash con Dropped

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Scaladoc dice 'During the back-off incoming messages are dropped' (actor-typed/src/main/scala/org/apache/pekko/actor/typed/SupervisorStrategy.scala:64, 100); el codigo guarda en stash hasta stashCapacity y publica Dropped al llenarse (actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:278-292); el spec lo afirma (actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:882-910, 912-936).
- **Alternativas:** (a) seguir el codigo y el spec (stash + Dropped), registrar la discrepancia; (b) seguir el Scaladoc (descartar siempre).
- **Recomendación:** Clasificacion: incertidumbre resuelta leyendo Pekko. Resuelto por lectura y spec: el codigo guarda en stash hasta stashCapacity y publica Dropped al llenarse (Supervision.scala:278-292) y SupervisionSpec.scala:882-936 lo afirma; el Scaladoc (SupervisorStrategy.scala:64, 100) es incorrecto. Seguir codigo y spec; no requiere al Owner (queda proposed solo para que lo ratifique como registro de la discrepancia). | Recomendacion previa: (a).
- **Filas afectadas:** AT-SUP-007.1; AT-SUP-009
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SUP-4 — Setup que falla durante un restart ilimitado (bucle o StackOverflowError)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:294-311 (no reinicia si falla el primer arranque con restarts ilimitados), 392-419 (restartCompleted captura con handleException y puede reintentar); antecedente goPekko S-3 (solo contexto, no vinculante).
- **Alternativas:** (a) reproducir el comportamiento de Pekko (reintento sin limite si el setup falla en un restart); (b) divergir: limitar reintentos de arranque tras restart o tratar la falla de arranque como fatal.
- **Recomendación:** Clasificacion: divergencia funcional posible. Evidencia nueva: SupervisionSpec.scala:779-832 afirma que un setup que falla durante un restart se reintenta (hijos de la encarnacion fallida se detienen) hasta que tiene exito, dentro del limite; con restart ilimitado el reintento no tiene tope (Supervision.scala:414-418). Seguir (a) salvo que el Owner acepte (b). Bloquea solo la rama ilimitada de AT-SUP-005. | Recomendacion previa: (b) como divergencia marcada solo si el Owner la acepta; hasta entonces (a).
- **Filas afectadas:** AT-SUP-005
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SUP-5 — Resume con falla de arranque: envoltura accidental ActorInitializationException

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:169-178 (ResumeSupervisor devuelve same) + actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala:240-243 (validateAsInitial rechaza same); actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:1107-1115 (se loguean TestException y ActorInitializationException). Antecedente goPekko S-5.
- **Alternativas:** (a) reproducir (el actor para y el padre ve ActorInitializationException con IllegalArgumentException como causa); (b) tipar la falla como InitializationFailed{cause} directamente.
- **Recomendación:** Clasificacion: divergencia funcional posible (forma del error). Consecuencia observable: el padre ve ActorInitializationException con IllegalArgumentException como causa; el actor termina. Bloquea AT-SUP-004 (forma del error); la parada y el log avanzan. | Recomendacion previa: (b) conservando el texto y la parada del actor (la envoltura exacta es accidental).
- **Filas afectadas:** AT-SUP-004
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SUP-6 — ScheduledRestart y ResetRestartCount como senales opacas que llegan al Behavior de usuario

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:198-203, 220-250; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:1032-1076 (el spec afirma que la senal llega). Antecedente goPekko S-4.
- **Alternativas:** (a) seguir Pekko: variante opaca de Signal con id de duenio que se propaga cuando no coincide; (b) consumirlas siempre en el supervisor duenio (no visibles al usuario).
- **Recomendación:** Clasificacion: arquitectura. Consecuencia observable: el spec afirma que ScheduledRestart llega al Behavior del usuario como senal (SupervisionSpec.scala:1032-1076). Bloquea AT-SUP-017; el backoff avanza. | Recomendacion previa: (a) porque el spec lo afirma; ocultar el tipo concreto.
- **Filas afectadas:** AT-SUP-017; AT-SUP-007.2
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SUP-7 — Padre/hijo clasico: decider clasico y excepcion agotada que sube al padre

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorAdapter.scala:55-58, 232-266; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/coexistence/TypedSupervisingClassicSpec.scala:61-72; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:335-338 (throw t al agotar withLimit). Depende de Q-X-8. Antecedentes goPekko S-2 y S-6.
- **Alternativas:** (a) si Q-X-8 = capa clasica: portar defaultDecider (ActorInitializationException/ActorKilled/DeathPact paran, resto reinicia) y log ERROR; (b) si Q-X-8 = nativo: solo semantica Stop/ChildFailed y sin hijos clasicos.
- **Recomendación:** Clasificacion: arquitectura (depende de Q-X-8). Consecuencia observable: sin capa clasica no hay hijos clasicos ni decider clasico. Bloquea AT-SUP-021 (y la rama clasica de AT-SUP-020/006); lo demas de SUP avanza. | Recomendacion previa: Seguir Q-X-8; (a) tal cual si hay capa clasica.
- **Filas afectadas:** AT-SUP-006; AT-SUP-020; AT-SUP-021
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SUP-8 — Aleatoriedad e instante inyectables en backoff

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:185-196 (ThreadLocalRandom), 430-441 (Deadline.now); tests con tiempo real (actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:912-958).
- **Alternativas:** (a) trait BackoffJitter y Clock inyectables con implementaciones reales y de test; (b) tokio::time::pause y semilla fija.
- **Recomendación:** Clasificacion: arquitectura. Consecuencia observable: ninguna con implementaciones reales; permite tests deterministas. No bloquea; coordinar con Q-T-TMR-4. | Recomendacion previa: (a) alineado con el reloj inyectable de Q-T-TMR-4.
- **Filas afectadas:** AT-SUP-007.1; AT-SUP-006
- **Unidades afectadas:** SUP
- **Origen:** typed-core

### Q-T-SYS-1 — Accesores JVM-only del sistema: threadFactory, dynamicAccess, printTree, logConfiguration

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/ActorSystem.scala:56-109, 179-185; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/internal/ActorSystemSpec.scala:155-165. Los inventarios viejos proponian excluir; la exclusion no esta autorizada.
- **Alternativas:** (a) ThreadFactory -> std::thread::Builder/hook de creacion de hilos, dynamicAccess -> registro de fabricas (Q-X-2), printTree -> arbol textual propio, logConfiguration -> log de config redactada; (b) proponer exclusion formal al Owner.
- **Recomendación:** Clasificacion: divergencia funcional posible / exclusion de alcance no autorizada. Resuelto por lectura: logConfiguration y printTree delegan en el sistema clasico (ActorSystemAdapter.scala:108, 115; ActorSystem.scala clasico:920, 1264-1301) y printTree esta documentado como formato no estable; threadFactory/dynamicAccess siguen pendientes de la decision de runtime (Q-X-4, Q-X-2). Consecuencia observable: ninguna para log/logConfiguration; printTree y dynamicAccess cambian de forma. Bloquea AT-SYS-007.4; AT-SYS-007.3 tiene contrato cerrado y su implementacion puede avanzar con formato propio. | Recomendacion previa: (a); mantener la fila en alcance con la diferencia observable documentada.
- **Filas afectadas:** AT-SYS-007.3; AT-SYS-007.4
- **Unidades afectadas:** SYS
- **Origen:** typed-core

### Q-T-SYS-2 — Redaccion de configuracion en Settings.toString y logConfiguration

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/ActorSystem.scala:343-346; actor/src/main/scala/org/apache/pekko/util/Helpers.scala:183-192; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/ActorSystemSpec.scala:30-46 (no filtrar user.name/user.home; Pekko PR 771).
- **Alternativas:** (a) misma regla: ocultar valores de variables de entorno y reemplazar user.name por <username>; (b) ocultar ademas claves con nombres sensibles (password, secret); (c) no redactar.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Resuelto por lectura: la regla es ocultar variables de entorno y reemplazar user.name (Helpers.scala:183-192); con user.name nulo/vacio replace(null) lanzaria NPE en la JVM (caso no afirmado). Consecuencia observable: los valores sensibles no aparecen en logs. No bloquea. | Recomendacion previa: (a) como minimo; (b) opcional como mejora marcada.
- **Filas afectadas:** AT-SYS-012; AT-SYS-006
- **Unidades afectadas:** SYS
- **Origen:** typed-core

### Q-T-SYS-3 — Buffer de arranque del guardian: limite de 1000 y StashOverflowException

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/GuardianStartupBehavior.scala:35, 49-51; ActorSystem.scala:319-322 envia Start antes de devolver el sistema.
- **Alternativas:** (a) construir el sistema completo antes de arrancar el guardian y omitir el buffer; (b) reproducir el limite de 1000 y el error; (c) buffer sin limite.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Resuelto por lectura: ActorSystem.scala:319-322 envia Start antes de devolver el sistema, por lo que el buffer de 1000 solo se usa si otro emisor encola antes de Start (por ejemplo via el sistema clasico); en un diseño nativo (a) el buffer se vuelve innecesario sin cambiar lo observable salvo StashOverflowException con >1000 mensajes tempranos. Bloquea solo la rama de overflow de AT-SYS-003. | Recomendacion previa: (a) manteniendo el contrato: ningun mensaje temprano se pierde; si se conserva buffer, reproducir (b).
- **Filas afectadas:** AT-SYS-003
- **Unidades afectadas:** SYS
- **Origen:** typed-core

### Q-T-SYS-4 — close() bloqueante y Drop del ActorSystem

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/ActorSystem.scala:148-166 (close desde 1.3.0 bloquea hasta terminar o TimeoutException); actor-typed-tests/src/test/scala-2.13+/org/apache/pekko/actor/typed/ActorSystemScala213PlusSpec.scala:28-34; actor-typed-tests/src/test/java/org/apache/pekko/actor/typed/ActorSystemTest.java:46-53.
- **Alternativas:** (a) close() bloqueante explicito y Drop que dispara terminate sin bloquear; (b) Drop bloqueante con runtime.block_on (riesgo de deadlock en async); (c) solo terminate().await.
- **Recomendación:** Clasificacion: divergencia funcional (Drop). Consecuencia observable: close() bloquea y puede lanzar TimeoutException; Drop no puede bloquear en async. Bloquea AT-SYS-005 (parte close); terminate/whenTerminated avanzan. | Recomendacion previa: (a). Documentar que try-with-resources/Using equivale a close() explicito.
- **Filas afectadas:** AT-SYS-005
- **Unidades afectadas:** SYS
- **Origen:** typed-core

### Q-T-TK-1 — API de TestProbe/ActorTestKit: bloqueante vs async

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/internal/TestProbeImpl.scala:160-252; actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/scaladsl/ActorTestKit.scala:238-272 | Cierre documental 2026-10-31: Leidos TestProbeImpl.scala y ActorTestKit.scala: los mensajes producidos con Predef.assert llevan el prefijo "assertion failed: " (stop de ActorTestKit, expectTerminated, within, TestInbox.expectMessage, expectEffect, childInbox) y los de assertFail/AssertionError no (expectMessage, receiveMessage, fish, ReplyInbox); expectNoMessage(max), el min de within, el intervalo de awaitAssert y ManualTime.timePasses no se dilatan con timefactor (AT-TK-002.6).
- **Alternativas:** (a) async fn sobre tokio con timeouts dilatados; (b) bloqueante sobre runtime multi-hilo; (c) ambas; ademas, para los mensajes de error: (i) conservar el prefijo "assertion failed: " donde Pekko lo produce, (ii) normalizar sin prefijo
- **Recomendación:** [Arquitectura; depende de Q-X-4 + representacion de mensajes] (a) o (c); mensajes de error conservados con (i): el texto es el contrato observable que fijan los specs. Consecuencias observables: API de TestProbe no bloqueante; texto de fallos identico. Bloquea: nombrar la API de TestProbe e impl de AT-TK-001.*/002.* hasta Q-X-4. Puede avanzar: AT-TK-004.*, 005.*, 006.1/006.2 y los contratos. [Recomendacion previa: (a) o (c); depende de Q-X-4; los mensajes de AssertionError se conservan]
- **Filas afectadas:** AT-TK-001.2;AT-TK-001.3;AT-TK-002.1;AT-TK-002.2;AT-TK-002.3;AT-TK-002.4;AT-TK-002.5;AT-TK-002.6;AT-TK-003.3;AT-TK-005.1
- **Unidades afectadas:** TK
- **Origen:** typed-extended

### Q-T-TK-2 — Captura de logs (LoggingTestKit) sin Logback

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/internal/LoggingTestKitImpl.scala; actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/internal/TestAppender.scala | Cierre documental 2026-10-31: Efecto observable fijado en AT-TK-006.4: un appender global captura eventos con nivel, mensaje, logger, MDC, causa, marcador y thread; los filtros se registran por sistema y un evento solo cuenta para el filtro mas reciente que coincide (filters.exists). Limites: causa por tipo exacto en vez de subclase y jerarquia de nombres de logger por "::".
- **Alternativas:** (a) tracing Layer de captura; (b) log crate con appender de prueba
- **Recomendación:** [Representacion que conserva el contrato, con limites] (a) tracing Layer global + registro de filtros (ver AT-TK-006.4). Consecuencias observables: mismos criterios de coincidencia; sin Logback no hay appender XML. Los limites (causa por tipo exacto, jerarquia de nombres) requieren al Owner solo si se aceptan como diferencia. Depende de Q-X-7 y Q-T-LOG-1. Bloquea: AT-TK-006.*, AT-TK-013 (impl). Puede avanzar: contrato. [Recomendacion previa: (a); depende de Q-T-LOG-1]
- **Filas afectadas:** AT-TK-006.1;AT-TK-006.2;AT-TK-006.3;AT-TK-006.4;AT-TK-006.5;AT-TK-013
- **Unidades afectadas:** TK
- **Origen:** typed-extended

### Q-T-TK-3 — Integraciones JUnit/ScalaTest y nombre del sistema por stack

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/scaladsl/ScalaTestWithActorTestKit.scala; actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/internal/TestKitUtils.scala:82-91 | Cierre documental 2026-10-31: Resuelta por lectura la parte del nombre del sistema: TestKitUtils.scala:82-91 usa testNameFromCallStack (pila JVM); en Rust se usa nombre explicito o module_path!/type_name (los hilos de libtest llevan el nombre del test).
- **Alternativas:** (a) helper/macro propio de Rust; (b) no portar JUnit (propuesta de exclusion, requiere autorizacion)
- **Recomendación:** [Exclusion de alcance con sustituto + incertidumbre resuelta] (a) helper/macro/fixture RAII propios de Rust; JUnit4/JUnit5/ScalaTest no se portan (exclusion que requiere autorizacion del Owner, no concedida). Consecuencias observables: sin TestKitJunitResource ni extension JUnit5; el sistema se crea y apaga por fixture. Bloquea: AT-TK-009.1-009.3 (impl). Puede avanzar: contratos y 009.4 (SerializationTestKit, ver Q-T-SER-1). [Recomendacion previa: (a)]
- **Filas afectadas:** AT-TK-001.1;AT-TK-009.1;AT-TK-009.2;AT-TK-009.3;AT-TK-009.4;AT-TK-013
- **Unidades afectadas:** TK
- **Origen:** typed-extended

### Q-T-TK-4 — BehaviorTestKit requiere interprete de Behavior sin runtime

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/internal/BehaviorTestKitImpl.scala; actor-testkit-typed/src/main/scala/org/apache/pekko/actor/testkit/typed/internal/StubbedActorContext.scala | Cierre documental 2026-10-31: BehaviorTestKitImpl.scala:170-185 usa Behavior.interpretMessage/interpretSignal/canonicalize directamente: el interprete puro es lo que necesita el testkit, no hace falta runtime. La igualdad de Behavior (efecto Spawned) requiere identidad en Rust.
- **Alternativas:** (a) interprete puro de Behavior reutilizado por el runtime (necesario con Q-X-8 b); (b) montar sobre el runtime con un ejecutor controlado
- **Recomendación:** [Arquitectura; depende de Q-X-8] (a) interprete puro de Behavior reutilizado por el runtime. Bloquea: AT-TK-003.*, 004.*, 005.*, 011, 012 (impl) hasta Q-X-8. Puede avanzar: contrato. [Recomendacion previa: (a)]
- **Filas afectadas:** AT-TK-003.1;AT-TK-003.2;AT-TK-003.3;AT-TK-003.4;AT-TK-003.5;AT-TK-003.6;AT-TK-003.7;AT-TK-004.1;AT-TK-004.2;AT-TK-004.3;AT-TK-004.4;AT-TK-004.5;AT-TK-004.6;AT-TK-004.7;AT-TK-005.1;AT-TK-005.2;AT-TK-005.3;AT-TK-011;AT-TK-012
- **Unidades afectadas:** TK
- **Origen:** typed-extended

### Q-T-TK-5 — cancelAll del TimerScheduler de BehaviorTestKit es un no-op (paridad bug-compatible o correccion)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** EffectfulActorContext.scala:191 (`override def cancelAll(): Unit = activeTimers.foreach(cancel)`): al ser `activeTimers` un Map[Any, TimerScheduled], `foreach` pasa la tupla (clave, efecto) a `cancel(key: Any)`; `activeTimers.keySet(tupla)` es falso (185), por lo que no cancela nada ni registra TimerCancelled. Ningun test lo ejercita (AT-TK-004.6). Incertidumbre resuelta por lectura de la semantica de Scala; falta confirmar con el jar oficial (no esta en tools/oracle/fetch-jars.sh).
- **Alternativas:** (a) paridad: cancelAll no cancela ni registra efectos; (b) corregirlo para que cancele todos los timers activos y registre TimerCancelled por cada uno
- **Recomendación:** [Divergencia funcional si (b)] (a): paridad documentada. Consecuencias observables: un test de BehaviorTestKit que use cancelAll no ve TimerCancelled ni deja de ver el timer activo. Bloquea: nada. Puede avanzar: AT-TK-004.6 con la caracterizacion; cualquier correccion es divergencia y requiere al Owner.
- **Filas afectadas:** AT-TK-004.6
- **Unidades afectadas:** TK
- **Origen:** typed-extended

### Q-T-TMR-1 — Tipo de la clave del timer (Any en Scala)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/TimerScheduler.scala:50-258 (key: Any); actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/TimerSchedulerImpl.scala:98 (Map[Any, Timer]).
- **Alternativas:** (a) TimerScheduler<M, K: Hash+Eq+Clone+Send>; (b) clave Box<dyn Any> con TypeId+Eq dinamico; (c) enum de claves por actor.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Consecuencia observable: claves tipadas en lugar de Any. Bloquea la firma de TimerScheduler (AT-TMR-001/002); la logica de generaciones avanza. | Recomendacion previa: (a); las variantes sin clave usan el mensaje como clave (M: Hash+Eq) o un id generado.
- **Filas afectadas:** AT-TMR-001; AT-TMR-002; AT-BEH-020
- **Unidades afectadas:** TMR; BEH
- **Origen:** typed-core

### Q-T-TMR-2 — NotInfluenceReceiveTimeout: marker de clase vs flag explicito

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/TimerSchedulerImpl.scala:126-130 (instanceOf); actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/adapter/ActorContextAdapter.scala:118-129.
- **Alternativas:** (a) flag no_influence_receive_timeout al iniciar el timer o trait NotInfluenceReceiveTimeout en M; (b) ignorar el marker.
- **Recomendación:** Clasificacion: representacion que conserva el contrato. Resuelto por lectura: la regla de no-reinicio la implementa el ActorCell clasico sobre cualquier mensaje con el marker (ReceiveTimeout.scala:40-42, 71-76; ReceiveTimeoutSpec.scala:151-297) y TimerSchedulerImpl solo propaga el marker del msg al TimerMsg (:126-130). Conserva el contrato un flag explicito o un metodo del mensaje. No bloquea: AT-TMR-007.2 ya tiene contrato cerrado; solo la firma depende de la respuesta. | Recomendacion previa: (a) flag explicito (el trait solo si M es un enum con metodo).
- **Filas afectadas:** AT-TMR-007.2; AT-CTX-008
- **Unidades afectadas:** TMR; CTX
- **Origen:** typed-core

### Q-T-TMR-3 — startPeriodicTimer deprecado: alias y semantica (la sobrecarga Java difiere de la Scala)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/TimerSchedulerImpl.scala:81-84 (Java: FixedDelay) vs 113-114 (Scala: FixedRate); actor-typed/src/main/scala/org/apache/pekko/actor/typed/scaladsl/TimerScheduler.scala:224-229 (doc: semantica de AtFixedRate). No se puede excluir sin autorizacion.
- **Alternativas:** (a) alias deprecado con semantica fixed rate (Scaladoc y Scala); (b) alias con la semantica de la sobrecarga Java (fixed delay); (c) proponer exclusion formal.
- **Recomendación:** Clasificacion: divergencia funcional posible (bug de Pekko). Resuelto por lectura: Scala FixedRate (TimerSchedulerImpl.scala:113-114), Java FixedDelay (:81-84); el Scaladoc de TimerScheduler.scala:224-229 describe fixed rate. No bloquea AT-TMR-001..004; bloquea solo AT-TMR-005. | Recomendacion previa: (a) y documentar la divergencia Java como bug conocido de Pekko.
- **Filas afectadas:** AT-TMR-005
- **Unidades afectadas:** TMR
- **Origen:** typed-core

### Q-T-TMR-4 — Reloj y scheduler inyectables (ManualTime) para timers, backoff, limites y uptime

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** AGENTS.md/docs/inventory/actor-typed.md: necesidad de reloj inyectable; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/TimerSpec.scala (TimingTest); actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:430-441; actor-typed/src/main/scala/org/apache/pekko/actor/typed/ActorSystem.scala:70-78.
- **Alternativas:** (a) trait Clock/Scheduler en el sistema con implementacion tokio y ManualTime; (b) tokio::time::pause().
- **Recomendación:** Clasificacion: arquitectura. Consecuencia observable: sin reloj inyectable los tests TimingTest (TimerSpec, ReceiveTimeoutSpec, ClassicSupervisingTypedSpec.expectNoMessage) son de tiempo real. Bloquea la validacion determinista, no la implementacion. | Recomendacion previa: (a) porque tambien sirve al grupo testkit.
- **Filas afectadas:** AT-TMR-003; AT-TMR-004; AT-SYS-009; AT-SYS-007.2; AT-SUP-006
- **Unidades afectadas:** TMR; SYS; SUP
- **Origen:** typed-core

### Q-TK-2 — TestActorRef/TestFSMRef y acceso a `underlyingActor` frente al modelo de propiedad de Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TestActorRef.scala:28-263 y TestFSMRef.scala:22-147, TestActorRefSpec.scala:30-358 y TestFSMRefSpec.scala:20-105 leídos completos (cierre 2026-10-31). underlyingActor devuelve en Pekko una referencia compartida y mutable al actor (TestActorRef.scala:125-134), que los specs leen mientras la CTD ejecuta receive en otro hilo sin sincronización (TcpListenerSpec.scala:177, TcpConnectionSpec.scala:104, FSMActorSpec.scala:288). El acceso por referencia es el único modo de uso observado en specs (sólo lectura de campos); setState y los proxies de timers se ejecutan fuera del receive.
- **Alternativas:** (a) `with_actor(|a| ..)` por cierre y `underlying_actor()` como guarda `!Send` sobre el candado reentrante de la CTD (estado en celda protegida, acceso serializado); (b) sólo `receive` síncrono sin acceso al actor (no porta TcpListenerSpec/TcpConnectionSpec/FSMActorSpec/TestActorRefSpec A7); (c) `Arc<Mutex<A>>` expuesto sin candado reentrante (interbloqueo al enviar mensajes con la guarda viva); (d) sin equivalente (exclusión: requiere autorización)
- **Recomendación:** [Clasificación: arquitectura] (a). Consecuencias observables: el acceso espera si otro hilo está ejecutando el actor (más estricto que Pekko); los tests deben soltar la guarda antes de enviar mensajes si quieren ver el estado modificado por ese mensaje; `state_name()/state_data()` devuelven clones. Bloquea: AC-TK-006.1 y AC-TK-007 en impl; los contratos están extraídos. Puede avanzar: AC-TK-006.2 (la CTD no depende de esta forma de acceso) y el resto del grupo.
- **Filas afectadas:** AC-TK-006.1 ; AC-TK-007
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-3 — EventFilter[T] por tipo de causa en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TestEventListener.scala:324-336 (ErrorFilter usa throwable.isInstance(cause)); TestEventListenerSpec.scala:36-64.
- **Alternativas:** (a) filtrar por `TypeId` del error con downcast; (b) filtrar por predicado `Fn(&dyn Error) -> bool`; (c) ambos
- **Recomendación:** [Clasificación: representación que conserva el contrato] (c); EventFilter[NoCause] = cualquier Error. Consecuencias: EventFilter por TypeId requiere downcast del error; javadsl.EventFilter(clazz) comparte el mismo mecanismo (AC-TK-011). Bloquea: nada.
- **Filas afectadas:** AC-TK-005.1 ; AC-TK-011
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-4 — API bloqueante vs asíncrona de TestKit (awaitCond, within, expectMsg, timePasses)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TestKit.scala:298-443 usa Thread.sleep y polling; ExplicitlyTriggeredScheduler.scala:67-81 duerme 100 ms reales.
- **Alternativas:** (a) API bloqueante (std::thread) igual que Pekko; (b) sólo async; (c) ambas, async como núcleo y bloqueante como envoltorio
- **Recomendación:** [Clasificación: arquitectura (modelo de ejecución de tests)] (c); relacionada con Q-X-4. Consecuencias: TestLatch/TestBarrier necesitan variante bloqueante y asíncrona (AC-TK-009). Bloquea: la API async de AC-TK-001.x hasta Q-X-4.
- **Filas afectadas:** AC-TK-001.1 ; AC-TK-001.2 ; AC-TK-001.5 ; AC-TK-005.2 ; AC-TK-008 ; AC-TK-013 ; AC-TK-009
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-5 — Origen del timefactor en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TestKitExtension.scala:35-37 sólo lee `pekko.test.timefactor`; no hay variable de entorno (corrige el inventario). Cierre 2026-10-31: confirmado por lectura que TestKitExtension sólo lee la clave `pekko.test.timefactor` (testkit/src/main/resources/reference.conf:14); TestLatch/TestBarrier dilatan con TestTimeFactor (TestLatch.scala:51, TestBarrier.scala:44).
- **Alternativas:** (a) sólo clave de config; (b) además una variable de entorno `RAKKA_TEST_TIMEFACTOR` como extensión sin equivalente en Pekko
- **Recomendación:** [Clasificación: incertidumbre resuelta por lectura; la variable de entorno es una extensión opcional sin equivalente en Pekko] (a): sólo la clave de configuración. Una variable de entorno sería una extensión de rakka que requiere autorización del Owner. Bloquea: nada.
- **Filas afectadas:** AC-TK-004 ; AC-TK-009
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-6 — Harness de tests para sustituir PekkoSpec/Coroner/ScalaTest

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** PekkoSpec.scala:38-148; TestKitUtils.scala:20-70; Coroner.scala sin leer. Cierre 2026-10-31 (leídos Coroner.scala, CoronerSpec, WithLogCapturing, PekkoJUnitActorSystemResource, PekkoSpec): Coroner usa ThreadMXBean/JMX (volcado de hilos y detección de deadlocks de sincronizadores); WithLogCapturing imprime el log del test sólo si falla; PekkoJUnitActorSystemResource crea/apaga el sistema por test.
- **Alternativas:** (a) crate `rakka-testkit` con un `TestSystem` por test; (b) macros `#[rakka::test]`; (c) helpers en `tests/common`
- **Recomendación:** [Clasificación: arquitectura (harness de tests)] (a) con (b) opcional; definir nombres de sistema desde el nombre del test. Consecuencias: Coroner sin pilas de otros hilos (limitación de std; deadlocks con parking_lot opcional). Bloquea: nada.
- **Filas afectadas:** AC-TK-012.1 ; AC-TK-012.2 ; AC-TK-014 ; AC-TK-012.2
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-7 — Interrupciones de hilo en la CallingThreadDispatcher (Thread.interrupt) no tienen equivalente en Rust

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** CallingThreadDispatcher.scala:258-338 captura, loguea y relanza InterruptedException; ActorModelSpec.scala:422-455 y 457-477 lo ejercen (ActorInterruptedException con causa "Ping!"; interrupción sin excepción).
- **Alternativas:** (a) excluir esos dos casos con justificación (JVM-específico) y portar el resto; (b) emular con un indicador de cancelación cooperativo por hilo (`CancelToken`) y adaptar los tests; (c) sin CTD multihilo
- **Recomendación:** [Clasificación: exclusión de alcance parcial] (a), salvo que el Owner pida (b). Consecuencias: dos casos de ActorModelSpec no portados 1:1. Bloquea: nada para el resto de AC-TK-006.2.
- **Filas afectadas:** AC-TK-006.2
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-8 — Manejadores asíncronos ejecutados en el hilo del emisor (CallingThreadDispatcher)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** En Pekko receive es síncrono, de modo que ejecutarlo en el hilo del emisor es trivial (CallingThreadDispatcher.scala:283-291). Si el manejador de rakka es `async fn`, ejecutarlo "en el hilo del emisor" exige un block_on sin reactor o un executor local.
- **Alternativas:** (a) CTD sólo para manejadores síncronos o async sin reactor (block_on mínimo); error explícito si el manejador necesita el reactor; (b) CTD con un runtime current_thread privado por llamada; (c) no ofrecer CTD y sustituirla por esperas
- **Recomendación:** [Clasificación: arquitectura (depende de Q-X-3/Q-X-4)] (a). Consecuencias: actores de prueba que hagan I/O de Tokio dentro del receive no pueden correr sobre la CTD. Bloquea: AC-TK-006.1, AC-TK-006.2, AC-TK-007 en impl, hasta definir el trait Receive y el runtime.
- **Filas afectadas:** AC-TK-006.1 ; AC-TK-006.2 ; AC-TK-007
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-9 — Límites del Coroner y exclusión de metrics/* del testkit

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Coroner.scala:37-254 usa ManagementFactory (ThreadMXBean) para volcar hilos y detectar deadlocks; metrics/* (MetricsKit, HdrHistogram…) es private[pekko], su Scaladoc lo descarta como micro-benchmarking (MetricsKit.scala:25-32) y sólo lo consume ActorCreationPerfSpec (actor-tests/.../ActorCreationPerfSpec.scala:131).
- **Alternativas:** (a) Coroner con informe reducido (hilos vivos y deadlocks vía parking_lot) y sin metrics/* (benchmarks con criterion fuera del contrato); (b) portar metrics/* con crates equivalentes; (c) sin Coroner
- **Recomendación:** [Clasificación: exclusión de alcance parcial] (a); la exclusión de metrics/* y de la parte JMX del informe del Coroner requiere confirmación del Owner. Bloquea: nada.
- **Filas afectadas:** AC-TK-012.2
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-TK-10 — Serializador de pruebas java-test (id 23) sin serialización Java

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** TestJavaSerializer.scala:30-52 usa ObjectOutputStream/ObjectInputStream; reference.conf del testkit:36-49 registra java-test, id 23 y binding JavaSerializable. Sin spec propio.
- **Alternativas:** (a) serializador de pruebas con el mismo id/nombre/binding por marcador y formato binario estándar (bincode/postcard); (b) no registrar nada; (c) exclusión
- **Recomendación:** [Clasificación: divergencia funcional (formato de bytes)] (a). Consecuencias: bytes no interoperables con Pekko JVM; contrato de selección por binding conservado. Bloquea: nada; depende de la política de serialización de AC-SER.
- **Filas afectadas:** AC-TK-015
- **Unidades afectadas:** TK
- **Origen:** classic-system

### Q-UTIL-18 — Zona horaria del sistema para Helpers.timestamp

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Helpers.scala:108-113: `timestamp(ms)` formatea con `ZoneId.systemDefault()` capturada al cargar Helpers; consumidor: StdOutLogger.timestamp (Logging.scala:1009). La biblioteca estándar de Rust no conoce zonas horarias (ni sus reglas de horario de verano). Medido en 2.0.0 (TS-LOCAL-01/02, zona fijada en GMT+05:30): el patrón y el cálculo de fechas ya coinciden para un desplazamiento fijo (`timestamp_at_utc_offset`).
- **Alternativas:** (a) añadir una dependencia con base de zonas (candidatas: `jiff`, o `chrono` con `iana-time-zone`; a verificar con `cargo deny check licenses`); (b) sin dependencia: `timestamp` recibe el desplazamiento respecto de UTC y quien lo llama lo decide (el logger usa UTC por defecto); (c) FFI a `localtime_r`/`GetTimeZoneInformation` (código `unsafe` por plataforma).
- **Recomendación:** (a) una dependencia mantenida y con licencia compatible; con (b) la salida de log no coincide con la de Pekko fuera de UTC. Consecuencia observable: sólo el texto de la hora en la salida estándar del logger.
- **Filas afectadas:** AC-UTIL-025
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-19 — fastHash y copyUSAsciiStrToBytes con texto no ASCII dependen del algoritmo que elija la JVM

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Unsafe.java:73-146: el algoritmo 1 (acceso reflexivo a `String.value`, que exige `--add-opens java.base/java.lang`) usa los bytes Latin-1 con extensión de signo; el algoritmo 0 usa `getBytes(US_ASCII)` (`?` por cada carácter no ASCII, y un par sustituto da un solo `?`, de modo que `fastHash` lanza ArrayIndexOutOfBoundsException). Medido en 2.0.0 con JDK 17 sin `--add-opens` (UN-03, sin grabar): `é` y `€` -> 1727796305, `aéb` -> 967922898, U+1F600 -> ArrayIndexOutOfBoundsException. Ningún consumidor de producción en actor/src/main ni actor-typed/src/main (sólo AsciiStringCopySpec).
- **Alternativas:** (a) reproducir el algoritmo 0 (el que corre sin opciones de JVM); (b) reproducir el algoritmo 1 (Latin-1 con signo; los caracteres > U+00FF dependen de la representación interna); (c) aceptar sólo texto ASCII y devolver `None` para el resto (lo implementado).
- **Recomendación:** (c): la función no tiene consumidores y los dos algoritmos discrepan entre sí.
- **Filas afectadas:** AC-UTIL-020
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-22 — Charsets y Base64 de ByteString sin dependencias externas

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ByteString.scala:207-215,630-640 y companion (`fromString(s, charset)`, `decodeString(charset)`, `encodeBase64/decodeBase64`); el oráculo (BS-18..BS-22 y BS-31..BS-33: uc-0471..uc-0475, uc-0484..uc-0486) acepta cualquier charset de la JVM por nombre (UTF-16, windows-1252, ...) y alias (`latin1`, `utf8`, `ascii`...). Q-UTIL-12 (c) dejó abierta la lista de charsets y la dependencia `base64`/`encoding_rs`.
- **Alternativas:** (a) UTF-8, US-ASCII e ISO-8859-1 con los alias medidos y Base64 propio (std no lo trae): sin dependencias nuevas; el resto de nombres falla con UnsupportedEncodingException; (b) añadir `encoding_rs` (y su tabla de alias) para el resto de charsets; (c) además `base64` en lugar del decodificador propio.
- **Recomendación:** (a): cubre todo lo que usa Pekko en main (UTF-8) y los tests; un charset exótico (UTF-16, windows-1252) falla con `UnsupportedEncodingException` hasta que un consumidor (IO/SER) lo pida. El Base64 propio reproduce los mensajes de error de la JVM (BS-22 y BS-32: 60 sopas de texto grabadas, más una corrida diferencial ad hoc de 900 entradas sin divergencias). Clasificación: dependencia externa. Bloquea: nada observable de lo ya implementado; AC-UTIL-006.6 queda `partial` (charsets).
- **Filas afectadas:** AC-UTIL-006.6
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-23 — Excepción de índice de ByteString/ByteIterator que depende de la representación

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ByteString.scala:1.7.1 168-307 / 2.0.0 ByteString1C.apply: `apply(idx)` sobre un ByteString1C indexa el array y lanza ArrayIndexOutOfBoundsException con el texto de la JVM (`Index 3 out of bounds for length 3`, caso BS-APPLY-1C); sobre ByteString1/ByteStrings lanza IndexOutOfBoundsException(idx) (BS-08: `3`, `-1`). `head`/`last` del vacío (ByteString1C.empty) lanzan la primera (BS-HEAD-EMPTY); `ByteIterator.head` agotado lanza `Index n out of bounds for length n` (IT-01 medido). Con `bytes::Bytes` no hay representación que elegir.
- **Alternativas:** (a) `apply`/`head`/`last` fallan siempre con `IndexOutOfBoundsException` cuyo mensaje es el índice (el texto de ByteString1/ByteStrings); `ByteIterator::head` devuelve `Option`; (b) reproducir el texto de la JVM del array compacto cuando el valor es un único fragmento completo; (c) devolver `Option<u8>` sin excepción.
- **Recomendación:** (a): la clase y el texto de ByteString1/ByteStrings son los que un programa ve con valores recortados o concatenados; el texto de la JVM del array compacto depende del tamaño del array subyacente, que `Bytes` no expone. Clasificación: representación. Bloquea: AC-UTIL-006.1 (`partial`: mensaje de `apply`/`head`/`last` sobre un valor compacto y del vacío).
- **Filas afectadas:** AC-UTIL-006.1
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-24 — ByteIterator: `++` entre arrays no contiguos y lecturas cortas

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ByteIterator.scala:61-80 (ByteArrayIterator.++): para dos ByteArrayIterator sobre arrays distintos construye `MultiByteArrayIterator(List(this, bai))` y después `this.clear()`: el iterador resultante conserva sólo el lado derecho (medido IT-CAT: `iter 0102 ++ 0304` -> len 2, `<0304>`; con ByteArrayIterator contiguos del mismo array sí concatena). Lecturas cortas: `getShort/getInt/getLong` sobre ByteArrayIterator no consumen nada y lanzan `next on empty iterator` (IT-09: len sigue en 2), pero MultiByteArrayIterator consume lo disponible antes de fallar (medido `iterrope x01 x02; getint` -> len 0); `getLongPart` consume siempre. 2.0.0 añade `getShort/Int/Long` por SWARUtil (ByteIterator.scala:136-160); en 1.7.1 todos consumían (contrato 006.4 desactualizado).
- **Alternativas:** (a) `++` concatena correctamente (sin pérdida del lado izquierdo) y las lecturas de primitivas cortas no consumen; (b) reproducir la pérdida del lado izquierdo y la diferencia según la representación; (c) no exponer `++` entre iteradores.
- **Recomendación:** (a) para las lecturas (ya implementado: atómicas, como ByteArrayIterator) y para `++`: pérdida de datos es un defecto de Pekko 2.0.0, no un contrato. Hasta que el Owner responda no se implementa `++` entre iteradores (AC-UTIL-006.4 queda `partial`). Clasificación: defecto de Pekko + representación.
- **Filas afectadas:** AC-UTIL-006.4
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-26 — Serialización de ByteString (proxy 0/1/2 y la identidad 3 nueva en 2.0.0)

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** ByteString.scala (2.0.0) `SerializationProxy` :2146-2170 y `Companion` :2164-2175: identidades ByteString1=0, ByteString1C=1, ByteStrings=2 y, nueva en 2.0.0, ByteString2=3 (ByteString.scala:1071); `writeObject` escribe el byte de identidad y `writeToOutputStream` (i32 BE de longitud + bytes por fragmento); `readFromInputStream` lanza `Invalid serialization id <n>` para otro valor. Q-X-3 (A) y Q-CFG-11 aceptadas: la serialización Java no existe hasta AC-SER. Ningún caso grabable: ObjectOutputStream no tiene equivalente.
- **Alternativas:** (a) no implementar nada hasta AC-SER; cuando exista, un formato propio (identidad `u8` 0..3, cuerpo i32 BE + bytes por fragmento) con los mismos tests de ida y vuelta; (b) implementar ya un `to_wire`/`from_wire` con ese formato; (c) excluir la fila (la serialización Java no tiene equivalente).
- **Recomendación:** (a): ningún efecto observable hoy; el formato de red de los mensajes lo decide AC-SER. AC-UTIL-006.8 queda `partial`. Clasificación: arquitectura (depende de AC-SER).
- **Filas afectadas:** AC-UTIL-006.8
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-31 — UnsynchronizedByteArrayInputStream: cambio del array tras construir y argumentos null

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor-tests/src/test/scala/org/apache/pekko/io/UnsynchronizedByteArrayInputStreamSpec.scala:165-171; actor/src/main/java/org/apache/pekko/io/UnsynchronizedByteArrayInputStream.java:31-32,79,96,127,133,204; docs/evidence/slices/classic-s100-cheap-util-022.md
- **Alternativas:** (a) no aplicable: bytes entregados por propiedad, misma asignación y mutación que no compila (el constructor de tres argumentos equivale a from_bytes(bytes.slice(..)), con el recorte a cargo del llamador); (b) stream sobre memoria mutable compartida; (c) mantener partial
- **Recomendación:** (a): clase @InternalApi cuyos consumidores no mutan el array; Q-REF-14 cubre sólo nombres, mensajes y colas, así que los null de bytes necesitan decisión propia. Bloquea el cierre de AC-UTIL-022.
- **Filas afectadas:** AC-UTIL-022, AC-IO-012
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-32 — Cadenas muy largas de causas enlazadas por tipos que no son PekkoException ni ConfigurationException

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/PekkoException.scala:17-22,38-43; docs/evidence/slices/classic-s100-divergent-2.md
- **Alternativas:** (a) diferencia aceptada: soltar la causa es del tipo que la contiene / (b) desmontar también los envoltorios conocidos (Arc, Box, SettingsError) y aceptar como diferencia los tipos del usuario / (c) mantener las filas partial
- **Recomendación:** (b): cubre lo que rakka construye; un tipo del usuario no puede desmontarse sin conocerlo
- **Filas afectadas:** AC-UTIL-004.1, AC-UTIL-004.2
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-UTIL-33 — La JDK emulada es la del oráculo (17): minimum-runnable -1 resuelve a 1 y no hay hilos virtuales

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** actor/src/main/scala/org/apache/pekko/util/JavaVersion.scala:22-26 ; actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:410-420 ; actor/src/main/scala/org/apache/pekko/dispatch/ForkJoinExecutorConfigurator.scala:39-45,103 ; actor/src/main/scala/org/apache/pekko/dispatch/VirtualThreadSupport.scala:81 (`isSupported = JavaVersion.majorVersion >= 21`: con 17 es false)
- **Alternativas:** (a) jdk_major = 17 (la JDK del oráculo oficial y la mínima de Pekko 2.0.0). Es la base actual del oráculo, fijada por Q-X-16 (aceptada: «el JDK del oráculo queda fijo en 17»), y no una restricción permanente autorizada de forma independiente por esta decisión: Q-X-19 (propuesta, sin respuesta) propone fijar el oráculo en JDK 21 o 25 y regrabar el corpus, y Q-UTIL-11 (aceptada con cambios) mantiene JavaVersion en alcance con un equivalente Rust; si el Owner acepta Q-X-19, jdk_major se revisa. Esta decisión no resuelve ni ratifica ninguna de ellas: minimum-runnable -1 → 1, `virtual-thread-executor` cae a su fallback y `virtualize` se ignora con el warning de Q-X-4 (Pekko en JDK 17 calla; el alcance es exactamente el de Q-X-4 (A, Owner 2026-11-18): virtualize y virtual-thread-start-number se aceptan y se ignoran con warning, minimum-runnable sigue el default -1; esta decisión sólo fija jdk_major) / (b) otra JDK
- **Recomendación:** (a). Fija la parte de hilos virtuales de Q-DSP-1; Q-DSP-1 (HOLD) queda reducida a los pools. Coordina con Q-DSP-6
- **Filas afectadas:** AC-UTIL-016.10 ; AC-DSP-008 ; AC-DSP-019
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation

### Q-X-19 — Fijar el oráculo en JDK 21 (o 25 LTS) y regrabar todo el corpus, para dejar de mezclar JDK 17 y 21

- **Estado:** propuesta (sin decisión del Owner)
- **Evidencia:** Q-X-16 (aceptada) fija el oráculo en JDK 17, pero #266 regrabó con JDK 21.0.13.1 los 77 casos NUM-RENDER (ch-0497..0528) y NUM-SHORT (ch-0778..0822): 70 salieron idénticos y 7 distintos (los antiguos NA:Q-CFG-30), así que el corpus mezcla dos JDK. Q-CFG-30: la representación más corta de un double cambió en JDK 19+; Rakka coincide con JDK 19+ (0 diferencias sobre 380 849 dobles con JDK 27, 5 con JDK 17) y el clasificador NA:Q-CFG-30 existe solo para esa diferencia. Hoy `oracle/run.sh` usa JDK 17 y los casos nuevos de P09 no dependen de la JDK (uc-0553 da el mismo stdout y stderr con JDK 17 y JDK 27). JDK 21 no está instalado en la máquina donde se midió; la disponibilidad de JDK 25 no se ha comprobado.
- **Alternativas:** (a) Seguir en JDK 17 (Q-X-16) con excepciones por familia: hoy NUM-RENDER y NUM-SHORT en JDK 21. (b) Pasar el oráculo y todo el corpus a JDK 21 y regrabarlo. (c) Pasar a JDK 25 LTS y regrabarlo.
- **Recomendación:** (b), sin regrabar nada hasta que el Owner responda. Clasificación: infraestructura del oráculo; no cambia el contrato de Pekko 2.0.0, pero puede cambiar los esperados de los casos que dependen de la JDK (p. ej. el texto de excepciones del JDK y el render de doubles). Bloquea: nada hoy; deja de mezclar JDK 17 y 21 y elimina la excepción de #266 y el clasificador NA:Q-CFG-30 si se elige (b) o (c). Reversible.
- **Filas afectadas:** todas las filas con casos grabados
- **Unidades afectadas:** todas
- **Origen:** classic-foundation

## 6. Respuestas del Owner por unidad

Decisiones por unidad que el Owner ya resolvió (las transversales figuran en la sección 4).

### Q-CELL-1 — Forma de receive (PartialFunction) y de la pila become/unbecome

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:384-410,545-556 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:602-615
- **Alternativas:** (a) fn(&mut self, &mut Context, msg) -> Handled y pila Vec<Box<dyn FnMut>> / (b) trait Behavior con enum de resultado / (c) macro receive!
- **Recomendación:** (a) con Handled::{Handled,Unhandled} para disparar unhandled(); la pila se limpia en restart y el receive original se re-evalúa tras unbecome con pila vacía [2026-10-31 cierre documental] Clasificación: arquitectura. Consecuencia observable: `Handled::Unhandled` dispara `unhandled()` (DeathPactException para Terminated; UnhandledMessage para el resto) igual que `Actor.aroundReceive`; emptyBehavior = siempre Unhandled; la pila se vacía en restart y `unbecome` con pila de 0/1 recupera `receive`. Bloquea: `impl` de AC-CELL-001/005 (y la firma de Actor para todo el crate). Puede avanzar: la documentación y los tests de ciclo de vida (se escriben contra el trait).
- **Filas afectadas:** AC-CELL-001 ; AC-CELL-005
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED, alternativa (a'), con condiciones. Conservar receive -> bool y adoptar una pila de comportamientos que reciben acceso mutable al actor y su contexto. Preservar el receive original. Replicar become con reemplazo y apilamiento. Replicar unbecome y sus condiciones de borde. Verificar reinicio, limpieza de instancia, unhandled y ciclo de vida. Evitar duplicación del estado del actor, Rc<RefCell> como solución artificial y unsafe innecesario. Mantener el borrado de tipos como detalle interno cuando sea necesario. Verificar el soporte de comportamientos que capturan estado externo; un puntero fn por sí solo puede resultar insuficiente. No congelar la firma pública definitiva hasta demostrar estos contratos mediante TDD. Q-EVT-7 permanece pendiente: presentar una propuesta específica para LoggingReceive que permita determinar si el mensaje está cubierto antes de ejecutar el comportamiento, sin duplicar efectos ni ejecutar receive dos veces. No autoriza otras decisiones, exclusiones ni desviaciones. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-CELL-2 — Interrupción de hilo (InterruptedException → ActorInterruptedException)

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:226-234,353-359 ; actor-tests/src/test/scala/org/apache/pekko/actor/dispatch/ActorModelSpec.scala:422-477
- **Alternativas:** (a) excluir; mapear la cancelación cooperativa de la tarea a un fallo normal no recuperable / (b) emular con un token de cancelación que convierte en ActorInterruptedError / (c) ignorar / (d) excluir únicamente la semántica específica de interrupción de hilos de la JVM y preservar los comportamientos observables de supervisión, suspensión, cancelación y ciclo de vida que sean aplicables a Rust, manteniendo el denominador de 520 contratos aplicables (redacción del paquete de decisiones presentado al Owner, donde llevaba la letra «b»; no es la alternativa (b) de esta ficha)
- **Recomendación:** Decidida por el Owner (2026-11-28; owner-decisions.tsv) y registrada por su semántica, no por la letra de una alternativa. Se excluye exclusivamente la semántica de interrupción de hilos de la JVM, incluido el Error adicional "Uncaught error from thread" cuando sea consecuencia exclusiva de volver a marcar el hilo interrumpido en Pekko. Se conservan todos los demás comportamientos observables aplicables a Rust (supervisión, suspensión, cancelación y ciclo de vida) y el denominador de 520 contratos aplicables: ActorInterruptedException y la interrupción durante la creación SÍ están en alcance (AC-CELL-021). Entre las alternativas de esta ficha el texto corresponde a la (d); la (a) (excluir sin implementar ni portar tests), recomendada antes, NO es la decisión. Esta decisión no cubre Q-CELL-14, que sigue proposed.
- **Filas afectadas:** AC-CELL-009 ; AC-CELL-013.1 ; AC-CELL-021 ; AC-CELL-030
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** Registrada por su descripción semántica y no por la letra de una alternativa, por instrucción del Owner: «Registrá la decisión por su descripción semántica explícita, no por la letra de la alternativa, para evitar ambigüedades.» Decisión: «Excluir exclusivamente la semántica de interrupción de hilos de la JVM, conservando todos los demás comportamientos observables aplicables a Rust.» «Excluir también el Error adicional "Uncaught error from thread" cuando sea consecuencia exclusiva de volver a marcar el hilo interrumpido en Pekko.» Texto anterior del Owner: «Preservar los comportamientos observables de supervisión, suspensión, cancelación y ciclo de vida que sean aplicables a Rust. Mantener el denominador de 520 contratos aplicables.» Registrada en representación del Owner por su autorización expresa. Extensión autorizada por el Owner (2026-12-12), texto del Owner: «The Owner authorizes extending the existing JVM thread re-interruption adaptation to the scheduler termination path. This does not authorize changes to observable termination failure semantics.» (Owner (instrucción en la sesión), 2026-11-28)

### Q-CELL-6 — Nombre de clase de un mensaje de usuario en el texto de PreRestartException

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:225-236 ; casos he-pre-restart* (scenario-hook-errors)
- **Alternativas:** (a) `class ?` para todo salvo `&str`/`String`, `Kill`, `ActorIdentity`, `Terminated` y `Failed` (`AnyMessage` es `dyn Any`, sin nombre de tipo; incluye primitivos como `i32` y los eventos del runtime) / (b) que el mensaje aporte su nombre de clase (cambia `tell`) / (c) registro de nombres por tipo
- **Recomendación:** (a) mientras no haya otra necesidad de nombres de clase de mensajes; String, Kill, ActorIdentity, Terminated y Failed ya usan el nombre de la JVM
- **Filas afectadas:** AC-CELL-007.1
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** aceptar (a): en el texto de PreRestartException un mensaje se nombra `class ?` salvo &str/String, Kill, ActorIdentity, Terminated y Failed, que llevan el nombre de la JVM (incluye primitivos como i32 y los eventos del runtime). Evidencia: Actor.scala:225-236 y casos he-pre-restart* (scenario-hook-errors). Registrada en representación del Owner por su instrucción expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-CELL-7 — Invocar el preRestart por defecto desde un override

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:627-633 ; casos ur-calls-super y ur-no-super* (scenario-pre-restart-unwatch)
- **Alternativas:** (a) repetir en el override sus tres pasos: unwatch y stop de cada hijo, luego post_stop (conducta actual, sin API nueva) / (b) helper publico que ejecute esos pasos y el override pueda llamar
- **Recomendación:** (b). Consecuencia de (a): un override no tiene equivalente de super.preRestart y no recibe un cambio posterior del default; omitir unwatch entrega Terminated o el mensaje de watchWith a la instancia nueva.
- **Filas afectadas:** AC-CELL-006
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** aceptar (b): helper público que ejecute los pasos del preRestart por defecto (unwatch y stop de cada hijo, luego post_stop) para que un override pueda llamarlo, como super.preRestart. Evidencia: Actor.scala:627-633 y casos ur-calls-super y ur-no-super* (scenario-pre-restart-unwatch). Pendiente de implementación. Registrada en representación del Owner por su instrucción expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-CELL-8 — La fábrica de Props no recibe ActorContext: un actor no puede crear hijos en su constructor

- **Estado:** aceptada con cambios
- **Evidencia:** actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorMiscSpec.scala:86-99 ; actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorHierarchySpec.scala:861-912 ; crates/rakka-actor/src/actor/props.rs Props::new(Fn() -> A)
- **Alternativas:** (a) permitir que la fábrica reciba el ActorContext de la celda que se está creando / (b) aceptar la divergencia y portar esos specs creando los hijos en pre_start / (c) dejar las aserciones bloqueadas
- **Recomendación:** (a), por Q-X-21 (c). Consecuencia hoy: los specs que crean hijos en el constructor no se pueden portar 1:1 y las filas afectadas quedan sin cerrar
- **Filas afectadas:** AC-CELL-002.1 ; AC-CELL-007.2 ; AC-CELL-013.2 ; AC-SUP-011
- **Unidades afectadas:** CELL ; SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED, alternativa (a). Autorizo que la fábrica de Props pueda recibir el contexto de la celda durante la creación del actor, preservando la semántica de Pekko 2.0.0. Condiciones: mantener una API idiomática de Rust; preservar Props::new para las fábricas que no necesitan contexto, siempre que sea técnicamente viable; no introducir contexto global, thread-local, unsafe ni mutabilidad compartida innecesaria; preservar la identidad, jerarquía, supervisión y registro de los hijos creados durante la construcción; verificar los fallos de construcción después de crear hijos; verificar la limpieza de hijos ante fallos de inicialización; preservar la semántica durante restart y recreate; no sustituir la creación durante el constructor por creación durante pre_start. Implementar mediante slices verticales pequeños, con TDD y evidencia del oráculo. No cerrar automáticamente los contratos desbloqueados. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-CELL-9 — Qué fallos del SPI de mailbox se atrapan al crear un actor

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala:721-726 ; actor/src/main/scala/org/apache/pekko/actor/RepointableActorRef.scala:112-121 ; crates/rakka-actor/src/actor/cell.rs
- **Alternativas:** (a) atrapar todo panic o Throwable desenrollado / (b) volver a lanzar los Throwable cuya clase no sería NonFatal en la JVM
- **Recomendación:** (a), implementada provisionalmente. Consecuencia: un Throwable con clase de error fatal también acaba en ConfigurationException o ActorInitializationException; en Pekko escaparía
- **Filas afectadas:** AC-CELL-027
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED con condiciones: la captura de panics recuperables mediante catch_unwind en la frontera de creación de actores, como adaptación explícita al modelo de fallos de Rust. Mantener la política establecida en Q-X-5. No reutilizar instancias potencialmente inconsistentes. Preservar la semántica de supervisión y limpieza. No intentar emular artificialmente NonFatal de Scala. No prometer recuperación ante panic=abort, abortos del proceso u otros fallos no recuperables. No utilizar AssertUnwindSafe sin justificación de sus invariantes. Registrar esta desviación acotada como excepción expresa a Q-X-21. Verificar que la implementación provisional integrada cumple estas condiciones antes de considerar cerrado el contrato. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-CELL-10 — Alcance de «no reutilizar instancias potencialmente inconsistentes» (condición de Q-CELL-9): class_name que lanza y retención en el restart

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:748-753 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala ; crates/rakka-actor/src/actor/cell.rs
- **Alternativas:** (a) no entregar ni reanudar sólo instancias cuya construcción o inicialización falló; usar la de class_name que lanzó y conservar las retenidas para postStop y supervisorStrategy / (b) tratar el panic de class_name como fallo de creación o de restart / (c) no volver a usar ninguna instancia que se haya desenrollado
- **Recomendación:** (a), conducta actual, sin decidir. Consecuencia: un actor con mutabilidad interior puede seguir con el estado que su class_name dejó a medias
- **Filas afectadas:** AC-CELL-027
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED (a). Preservar las instancias fallidas exclusivamente para limpieza cuando corresponda. No reutilizar instancias cuya construcción falló para procesar mensajes. Documentar el fallback de class_name() y verificar que no comprometa la limpieza ni la supervisión. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-CELL-11 — Marca NoStackTrace de DeathPactException y ActorKilledException: un decider que clasifica por scala.util.control.NoStackTrace

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:177,281-284 ; crates/rakka-actor/src/actor/fault.rs ; crates/rakka-actor/src/actor/cell.rs
- **Alternativas:** (a) sin marca: los Throwable de Rakka no llevan traza y is_a("scala.util.control.NoStackTrace") es falso para las dos / (b) que las clases conocidas DeathPactException y ActorKilledException respondan también is_a("scala.util.control.NoStackTrace") / (c) modelar interfaces en Throwable
- **Recomendación:** Recomendación inicial: (b). Decidida por el Owner (aceptada el 2026-11-28, registrada el 2026-11-28; owner-decisions.tsv): alternativa (b) con condiciones: conservar la semántica observable del decider; las diferencias de logging quedan trazadas y no se consideran excluidas. Implementada (b), con el texto del envío fallido (Dispatch.scala:143-146); casos nst-* y MBX-TQ-08..09. El formato de la traza (Logging.scala:1167) queda en Q-EVT-8
- **Filas afectadas:** AC-CELL-004 ; AC-DW-007
- **Unidades afectadas:** CELL
- **Origen:** classic-cell
- **Respuesta del Owner:** Autorización de registro (2026-11-28): «Q-CELL-11 — Autorizo su registro en owner-decisions.tsv, conforme a la alternativa B previamente aceptada. No excluyas las diferencias de logging pendientes.» Texto aceptado antes (2026-11-28): «F — Q-CELL-11: acepto la alternativa B para reproducir la clasificación NoStackTrace de ActorKilledException y DeathPactException. Conservá la semántica observable del decider. Las diferencias de logging deben quedar trazadas y no se consideran excluidas automáticamente.» Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-CELL-15 — Cola de mensajes null en la comprobación del tipo de mailbox

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:93-100
- **Alternativas:** (a) no aplicable sólo si se demuestran las tres condiciones: el sistema de tipos impide representar el estado, no hay una situación semánticamente equivalente alcanzable en Rust y no se pierde comportamiento observable necesario / (b) representar el estado ausente
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a).
- **Filas afectadas:** AC-CELL-026
- **Unidades afectadas:** CELL
- **Origen:** classic-foundation
- **Respuesta del Owner:** Cola null (AC-CELL-026): no aplicable sólo si se demuestran las tres condiciones. «Autorizo clasificar como no aplicables los casos de null en nombres, mensajes y colas únicamente cuando: El sistema de tipos impida representar ese estado. No exista una situación semánticamente equivalente alcanzable en Rust. No se pierda comportamiento observable necesario. [...] Registrá cada decisión individualmente.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-CFG-3 — checkValid contra reference.conf (Typesafe Config) con un parser propio

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:395-402: `cfg.checkValid(defaultReference.withoutPath("pekko.actor.internal-dispatcher"), "pekko")`. Las reglas (compatibilidad de tipos, listas, objetos, mensaje agregado `ValidationFailed`) pertenecen a Typesafe Config 1.4.9, que no está en upstream/pekko; ningún test de Pekko las afirma.
- **Alternativas:** (a) implementar checkValid con tabla de compatibilidad documentada y escenarios del jar; (b) omitirlo y fallar al leer cada clave; (c) reducirlo a presencia de claves.
- **Recomendación:** (a) si Q-X-1 elige parser propio; con (b)/(c) se pierde 'fail-fast con lista de errores'. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA (depende de Q-X-1). Consecuencias observables: sin checkValid un sistema arranca con configuración mal tipada y falla más tarde, clave a clave, sin la lista agregada `ValidationFailed`. Bloquea: AC-CFG-019 (y la parte fail-fast de AC-CFG-002). Puede avanzar: lectura de cada clave en Settings.
- **Filas afectadas:** AC-CFG-019, AC-CFG-002
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a): se implementa checkValid porque Q-X-1 es parser propio. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-4 — Fidelidad de errores y render de Config (tipos y textos de ConfigException, renderWithRedactions)

- **Estado:** aceptada
- **Evidencia:** DeployerSpec.scala:144-161 exige ConfigException.WrongType; el golden config-hocon.golden fija mensajes (TYPE-*, SUB-*, DUR-ERR, SIZE-ERR); Helpers.scala:178-192 renderiza con ConfigRenderOptions.defaults (formato propio de Typesafe).
- **Alternativas:** (a) enum de errores con las mismas categorías y mensajes del golden; (b) mismas categorías, mensajes propios; (c) textos exactos sólo donde un test de Pekko los afirme.
- **Recomendación:** (a) para los mensajes del golden; render sin exigir igualdad textual. [Cierre documental 2026-10-31] Clasificación: representación (errores) con riesgo de divergencia de mensajes. Consecuencias observables: `ConfigException.WrongType` exigido por DeployerSpec.scala:144-161; mensajes del golden. Bloquea: AC-CFG-017.* (golden) y AC-UTIL-002.4/.5 (impl); puede avanzar: AC-CFG-002/005 con tipos de error propios.
- **Filas afectadas:** AC-CFG-002, 005, 012.1, 017.*, AC-UTIL-002.4, AC-UTIL-002.5
- **Unidades afectadas:** CFG, UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a). Los mensajes de error de Config 1.4.9 son contrato. Condición: volver a grabar el golden de HOCON con el CLI del oráculo (jshell está deprecado). (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-5 — Valor de `pekko.version` y de `ActorSystem.Version` en rakka

- **Estado:** aceptada con cambios
- **Evidencia:** reference.conf:10-11 (`include "version"`), project/VersionGenerator.scala:18-25 (genera version.conf y Version.scala), ActorSystem.scala:485-487 (error si difieren), ConfigSpec.scala:41-42.
- **Alternativas:** (a) la versión de Pekko portada ("1.7.1"); (b) la versión del crate (CARGO_PKG_VERSION); (c) ambas: `pekko.version` fijo en 1.7.1 y una constante aparte del crate.
- **Recomendación:** (a) mientras la fuente de verdad sea Pekko 1.7.1; así `PekkoVersion.require` de librerías se comporta igual. [Cierre documental 2026-10-31] Clasificación: representación; incertidumbre NO resoluble con las fuentes (es una decisión de producto). Consecuencias observables: `ActorSystem.Version`, `pekko.version` y `PekkoVersion.require`. Bloquea: AC-CFG-003, AC-UTIL-005.1; puede avanzar: el resto.
- **Filas afectadas:** AC-CFG-003, AC-UTIL-005.1
- **Unidades afectadas:** CFG, UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a) con el valor "2.0.0" (la referencia pasó de 1.7.1 a 2.0.0, Q-X-11). (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-6 — Fuentes de la config de aplicación cuando no se pasa Config

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:281 y docs/src/main/paradox/general/configuration.md:18-53: `ConfigFactory.load(cl)` = application.conf/json/properties del classpath + system properties + `config.resource`; reference.conf de cada jar.
- **Alternativas:** (a) application.conf del directorio de trabajo + variables de entorno con prefijo + reference.conf embebidos de las crates; (b) sólo reference.conf embebido y config explícita; (c) además un equivalente a `-Dkey=value` por línea de comandos.
- **Recomendación:** (a) con una ruta configurable; documentar que no hay classpath scanning. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA (fuentes de configuración). Consecuencias observables: cómo se localiza application.conf/variables; no cambia el contrato de merge (golden FB-*). Bloquea: AC-CFG-001 (carga por defecto); puede avanzar: `ActorSystem::new(config)` con config explícita.
- **Filas afectadas:** AC-CFG-001
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-7 — Claves de JVM: qué semántica tienen en Rust (daemonic, jvm-exit-on-fatal-error, jvm-shutdown-hooks, fail-mixed-versions, java-flight-recorder.enabled, home)

- **Estado:** aceptada
- **Evidencia:** reference.conf:14-15,85-110; ActorSystem.scala:463-472; CoordinatedShutdownSpec.scala:632-645 (conteo de hooks).
- **Alternativas:** (a) aceptar todas; mapear daemonic a hilos del runtime, jvm-exit a abort/exit, jvm-shutdown-hooks a manejadores de señales; ignorar con aviso fail-mixed-versions y java-flight-recorder; (b) rechazar las claves sin sentido.
- **Recomendación:** (a); la clave siempre se acepta para no romper configs de Pekko. [Cierre documental 2026-10-31] Clasificación: EXCLUSIÓN PARCIAL de comportamiento JVM con aceptación de claves (daemonic, jvm-exit-on-fatal-error, jvm-shutdown-hooks, fail-mixed-versions, java-flight-recorder.enabled, home). Evidencia añadida: la clave jvm-shutdown-hooks cuenta hooks en CoordinatedShutdownSpec.scala:632-645. Consecuencias observables: sólo el comportamiento al terminar el proceso. Bloquea: AC-CFG-007 y AC-UTIL-016.11 (impl); puede avanzar: aceptar y validar las claves.
- **Filas afectadas:** AC-CFG-007, AC-UTIL-016.11
- **Unidades afectadas:** CFG, UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-8 — Nombres estables para el registro de extensiones/fábricas (FQCN con `$` de objeto Scala)

- **Estado:** aceptada
- **Evidencia:** reference.conf:78 usa `org.apache.pekko.serialization.SerializationExtension$`; ReflectiveDynamicAccess.scala:69-87 resuelve `fqcn$` y luego `fqcn`; ExtensionSpec.scala:143 lista `InstanceCountingExtension` con y sin `$`.
- **Alternativas:** (a) registrar ambos nombres (con y sin `$`) para cada extensión; (b) normalizar quitando `$` al resolver; (c) claves propias de Rust y tabla de alias de los FQCN de Pekko.
- **Recomendación:** (b): mantiene el reference.conf sin cambios y los duplicados siguen creando una sola instancia. [Cierre documental 2026-10-31] Clasificación: representación (nombres estables). Consecuencias observables: reference.conf con `...SerializationExtension$` debe cargar la misma extensión una sola vez. Bloquea: AC-CFG-006 y AC-EXT-003; puede avanzar: AC-EXT-001.*, AC-EXT-002.
- **Filas afectadas:** AC-CFG-006, AC-EXT-003 [asociacion explicita por contrato, cierre P05: AC-UTIL-016.7]
- **Unidades afectadas:** CFG, EXT, UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-9 — Proveedor distinto de local (remote, cluster, FQCN) en un sistema solo-local

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:107-145 y 410-420; remote/cluster están fuera del módulo; ProviderSelectionSpec.scala:38-67 sólo prueba la selección, no la carga de la clase.
- **Alternativas:** (a) `ProviderSelection` completo, pero crear el sistema con Remote/Cluster/Custom no registrado devuelve un error de configuración que nombra la clase; (b) rechazar `remote`/`cluster` al parsear Settings; (c) permitir proveedores registrados por el usuario (punto de extensión para remote).
- **Recomendación:** (a) + (c): deja la puerta abierta a remote sin implementarlo. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA (alcance de remote/cluster). Consecuencias observables: mensaje de error al pedir `remote`/`cluster`/FQCN en un sistema solo local. Bloquea: AC-CFG-008; puede avanzar: provider `local`.
- **Filas afectadas:** AC-CFG-008, AC-SYS-018
- **Unidades afectadas:** CFG, SYS
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a)+(c). (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-10 — pekko.use-slf4j / amendSlf4jConfig

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:343-376, actor-typed reference.conf:68, ConfigSpec.scala:186-203. Depende de si los loggers son actores o un backend (Q-X-7).
- **Alternativas:** (a) no portar la función si Q-X-7 elige un backend de logging; (b) portarla con un 'logger' registrado como Slf4jLogger equivalente.
- **Recomendación:** Sigue a Q-X-7. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA (depende de Q-X-7). Consecuencias observables: `pekko.use-slf4j` agrega Slf4jLogger/Slf4jLoggingFilter. Bloquea: AC-CFG-018; puede avanzar: AC-CFG-004 sin esa clave.
- **Filas afectadas:** AC-CFG-004, AC-CFG-018
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-11 — serialize-messages / serialize-creators / no-serialization-verification-needed-class-prefix

- **Estado:** aceptada con cambios
- **Evidencia:** Dispatch.scala:171-223, Children.scala:283-307, SerializeSpec.scala:310-361, DispatchSpec.scala:29-41; en Rust los mensajes son `Box<dyn Any + Send>` (Q-X-3).
- **Alternativas:** (a) portar el chequeo sólo para tipos con serializador registrado; (b) no portar los dos modos y rechazar las claves en `on`; (c) portar con un trait `Verifiable` opt-in.
- **Recomendación:** (a) cuando exista AC-SER; mientras tanto las claves se aceptan en `off`. [Cierre documental 2026-10-31] Clasificación: DIVERGENCIA FUNCIONAL potencial (los mensajes en Rust son `Box<dyn Any + Send>`, Q-X-3) y dependencia de AC-SER. Consecuencias observables: verificación de serialización en `serialize-messages`/`serialize-creators` y el prefijo `no-serialization-verification-needed-class-prefix`. Bloquea: AC-CFG-010 (y AC-UTIL-006.8); puede avanzar: aceptar las claves en `off`.
- **Filas afectadas:** AC-CFG-010 [asociacion explicita por contrato, cierre P05: AC-UTIL-016.12]
- **Unidades afectadas:** CFG, SER, UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar las claves; con la opción en `on` el arranque falla con un error de configuración (no un no-op silencioso) hasta que exista AC-SER. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-12 — Deploy.withFallback descarta los tags de `this`

- **Estado:** aceptada
- **Evidencia:** Deployer.scala:109-117 crea el Deploy resultante con `Deploy(path, config..., mailbox)` sin pasar `tags`; withTags existe aparte (línea 119-120). Ningún test lo afirma.
- **Alternativas:** (a) reproducir (los tags no sobreviven al merge); (b) conservar los tags de `this` y registrar la diferencia.
- **Recomendación:** (a) hasta que un test o consumidor de tags (cluster) diga lo contrario. [Cierre documental 2026-10-31] Clasificación: incertidumbre RESUELTA parcialmente por lectura: Deploy.withFallback (Deployer.scala:109-117) no copia `tags`; en el árbol fijado los únicos usos de `tags` son `Props.withTags` (Props.scala:217) y `DaemonMsgCreateSerializer.scala:78-79,170` (remote, fuera de estos módulos); ningún test de actor-tests los toca. No se puede decidir con las fuentes del módulo. Consecuencias observables: tags de un Props que se mezcla con un Deploy de configuración. Bloquea: nada en pekko-actor; puede avanzar: AC-CFG-013 con (a).
- **Filas afectadas:** AC-CFG-013
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-13 — ActorSystemSetup: identidad por clase concreta del Setup

- **Estado:** aceptada
- **Evidencia:** ActorSystemSetup.scala:48-49,76-87 indexa por `getClass`; ActorSystemSetupSpec.scala:39-55.
- **Alternativas:** (a) `HashMap<TypeId, Arc<dyn Any + Send + Sync>>` con `TypeId` del tipo concreto; (b) trait `Setup` con `fn key() -> &'static str`.
- **Recomendación:** (a). [Cierre documental 2026-10-31] Clasificación: representación (identidad por clase concreta del Setup). Consecuencias observables: dos Setup del mismo tipo se reemplazan (ActorSystemSetupSpec.scala:39-45). Bloquea: nada; (a) es suficiente.
- **Filas afectadas:** AC-CFG-015
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-CFG-15 — Descripción de origen de los valores de configuración en errores y en el render (`String: N`, archivo, `env variables`)

- **Estado:** aceptada con cambios
- **Evidencia:** Casos grabados: todos los mensajes de error llevan el prefijo `String: <línea>: ` (texto) y `renderWithRedactions` imprime `# String: <línea>` antes de cada valor, `# env variables` y `"<env variable>"` para variables de entorno (RW-01..06); un archivo sería `<ruta>: <línea>` (no medido: el oráculo sólo carga texto y los dos reference.conf desde jar).
- **Alternativas:** (a) reproducir el formato de Typesafe: `String: N` para texto, `<ruta>: N` para archivos, `env variables`; el render con comentarios de origen. (b) mensajes y render sin descripción de origen (más cortos, distintos de los medidos). (c) (a) para texto y entorno y, para archivos, el formato `<ruta>: N` sin medir.
- **Recomendación:** (c). Clasificación: representación. Consecuencias observables: los textos de `ConfigError::message()` y de `Settings.toString`; con (b) cambian todos. P07 implementa (a) para texto y entorno; la ruta de archivo queda sin implementar (los valores de `Config::load` dicen `String: N`).
- **Filas afectadas:** AC-UTIL-002.5, AC-CFG-017.1, AC-CFG-017.2, AC-CFG-017.3, AC-CFG-017.4, AC-CFG-017.5, AC-CFG-017.7, AC-CFG-019, AC-CFG-002, AC-CFG-004, AC-CFG-005, AC-CFG-006, AC-CFG-007, AC-CFG-009, AC-CFG-010, AC-CFG-011, AC-CFG-018
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED (a). Preservar el origen de los errores de configuración: texto, entorno y archivo. Autorizada la reorganización de la verificación correspondiente a archivos entre AC-CFG-001 y AC-UTIL-002.5, preservando íntegramente los criterios de aceptación y la trazabilidad. No cerrar contratos cuyo comportamiento siga pendiente. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-CFG-30 — Dígitos de Double.toString en el render de números (JDK 17 no siempre da la cadena más corta)

- **Estado:** aceptada
- **Evidencia:** D-BUG-01 (refinement-01): el render de un número muestra su valor (Typesafe: un double entero que cabe en long se muestra como long; el resto con Double.toString de Java). Rust usa los dígitos más cortos que identifican el double, con la regla de 2 cifras de Java para 1 dígito. Medido con 380 849 doubles aleatorios no enteros (semilla 42) contra JDK 17: 362 difieren. Medido después contra JDK 27 (semántica de JDK 19+, Javadoc de Double.toString): 357 son EMPATES EXACTOS (el valor está a mitad de camino entre dos candidatos de la misma longitud; JDK 17 y JDK 19+ eligen la última cifra par, `Display` de Rust la mayor) y eran un fallo de rakko, no de JDK; 5 son bugs de JDK 17 (JDK 19+ coincide con rakko; JDK-4511638), a los que se suma `2e23` (JDK 17 imprime 1.9999999999999998E23). Nota sobre D-BUG-01: esos 357 empates se atribuyeron mal a JDK en la medición de D-BUG-01; eran un fallo del render de rakko (desempate por redondeo hacia arriba de la std de Rust), corregido en Q-CFG-30.
- **Alternativas:** (a) rakko sigue JDK 19+: dígitos más cortos, el más cercano al valor exacto y la cifra par en un empate exacto (el empate se detecta con aritmética entera: el valor exacto es mantisa·2^exp); el replay clasifica como NA:Q-CFG-30 solo los casos con la firma del bug de JDK 17. (b) reproducir el algoritmo FloatingDecimal de JDK 17: exige leer código de OpenJDK, prohibido por Q-X-18. (c) aceptar los 357 empates como diferencia: descartada, es un fallo de rakko.
- **Recomendación:** (a). Clasificación: comportamiento observable menor. Consecuencia: el render de un double sigue la semántica de JDK 19+ (cadena más corta); difiere de JDK ≤ 18 en unos 5 de 380 849 dobles aleatorios (≈0,0013 %) y en valores como 2e23, solo en la última cifra; no afecta a getters ni a reference.conf.
- **Filas afectadas:** AC-CFG-017.1;AC-UTIL-002.5
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a) con la premisa corregida: 357 de las 362 diferencias eran empates exactos mal resueltos por rakko (se corrigen: cifra par) y 5 son bugs de JDK 17; el replay las clasifica como NA:Q-CFG-30 por firma, sin listas de casos. (Owner (respuesta en el hilo de la tarea Q-CFG-30), 2026-11-19)

### Q-CFG-37 — Redacción de una concatenación que contiene una variable de entorno (`prefijo-${SECRETO}`) en `renderWithRedactions`

- **Estado:** aceptada
- **Evidencia:** Pekko 2.0.0 (`Helpers.scala:180-194`) renderiza con `setShowEnvVariableValues(false)`; Typesafe Config 1.4.9 sólo oculta el valor cuyo origen es la variable de entorno. Una concatenación recibe el origen `merge of ...` y se imprime completa, vaya la variable delante o detrás (medido con el oráculo, `ConfigOriginOracle`, casos `render` co-0051, co-0053 y co-0054, que se graban en las ramas siguientes). Rust hoy da a la concatenación el origen de su primera pieza: la oculta si la variable va primero (más estricto que Pekko) y la imprime si va primero el texto (lo que la nota de AC-UTIL-002.5 llama fuga de redacción). Una variable sola, o concatenada sólo consigo misma, queda oculta en los dos (co-0031, co-0052). Es relevante para la seguridad: `Settings.toString` usa este render; los mensajes de error no lo usan y pueden citar el valor.
- **Alternativas:** (a) Reproducir Pekko: toda concatenación que mezcla la variable con otro texto se imprime completa, con comentario `merge of ...`; no se implementa. (b) Mantener la redacción estricta de Rust como diferencia aprobada por el Owner y ampliarla: orígenes `merge of ...` como Pekko en errores y comentarios, pero ocultar todo valor que contenga una variable de entorno, vaya donde vaya; co-0051, co-0053 y co-0054 quedan como diferencia aprobada y marcada caso por caso. (c) Mantener exactamente la conducta de hoy (oculta sólo si la variable va primero) como diferencia aprobada, con los orígenes de Pekko en los errores; requiere código nuevo y conserva el caso en que el secreto se imprime.
- **Recomendación:** (b). Instrucción del Owner del 2026-11-28, registrada en `owner-decisions.tsv` (2026-11-28): «Mantener la protección de secretos de Rakka. No reproducir la exposición de valores sensibles de Typesafe Config. Autorizo esta diferencia semántica exclusivamente por razones de seguridad. Documentá su alcance exacto y agregá pruebas de regresión, incluyendo interpolaciones parciales como prefix-${SECRET}. El oráculo debe distinguir esta diferencia aprobada de una divergencia inesperada, sin ocultarla ni eliminar silenciosamente el escenario.». Alcance: `render_with_redactions` (y `Settings.toString`) oculta todo valor de texto que salió de una variable de entorno o contiene uno (concatenado delante, detrás, en medio o varios, también a través de otra clave, en objetos y listas y con `${?X}`), y `{:?}` de `Config`, `ConfigValue`, `Settings` y `Deploy` tampoco lo imprime; orígenes y comentarios siguen a Typesafe. `Display` de `Deploy` también lo oculta (Q-CFG-39). Siguen exponiendo el valor: los getters y toda cadena que salió de ellos, los mensajes de error (no usan el render que oculta) y `render_concise`. Se implementa en las ramas siguientes. No bloquea el cierre de AC-CFG-017.2 a 017.5.
- **Filas afectadas:** AC-UTIL-002.5
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** Protección de secretos: diferencia semántica aprobada por seguridad. Instrucción: «Mantener la protección de secretos de Rakka. No reproducir la exposición de valores sensibles de Typesafe Config. Autorizo esta diferencia semántica exclusivamente por razones de seguridad. Documentá su alcance exacto y agregá pruebas de regresión, incluyendo interpolaciones parciales como prefix-${SECRET}. El oráculo debe distinguir esta diferencia aprobada de una divergencia inesperada, sin ocultarla ni eliminar silenciosamente el escenario.» Alcance y evidencia: docs/evidence/config-env-redaction.md; casos co-0051, co-0053 y co-0054 en cases/approved-differences.tsv. Registrada en representación del Owner por su autorización expresa: «Sí, autorizo explícitamente registrar las tres decisiones adicionales en owner-decisions.tsv» y «Registrar Q-CFG-37 y Q-CFG-38 conforme a las decisiones aprobadas». (Owner (instrucción en la sesión), 2026-11-28)

### Q-CFG-38 — Cierre de AC-CFG-017.2 a .5 con AC-CFG-001 `partial`: dependencia semántica específica

- **Estado:** aceptada
- **Evidencia:** Las cuatro filas declaran `depends_on` AC-CFG-001, que sigue `partial` por Q-CFG-14, Q-CFG-16, el caso grabado de `Config::load` (A5) y el origen de archivo (A6, ya asignado a esa fila). Tabla por fila en `docs/evidence/config-env-rows.md`.
- **Alternativas:** (a) cerrar una fila cuando ninguna cláusula pendiente de la dependencia es necesaria para su conducta, con evidencia individual y revisión independiente. (b) esperar a que AC-CFG-001 esté `done`.
- **Recomendación:** (a). Registrada en `owner-decisions.tsv` (2026-11-28): «Autorizo aplicar el criterio de dependencias semánticas específicas a AC-CFG-017.2, .3, .4 y .5. No es obligatorio cerrar AC-CFG-001 si ninguna de sus cláusulas pendientes es necesaria para esos contratos. Exijo evidencia individual y revisión independiente antes de marcar cada fila como done.» Revisión independiente del 2026-11-28: .3, .4 y .5 pueden pasar a `done`, .2 sólo tras grabar la unidad `m`.
- **Filas afectadas:** AC-CFG-017.2, AC-CFG-017.3, AC-CFG-017.4, AC-CFG-017.5
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** Cierre por dependencias semánticas específicas de AC-CFG-017.2 a .5. Instrucción: «Autorizo aplicar el criterio de dependencias semánticas específicas a AC-CFG-017.2, .3, .4 y .5. No es obligatorio cerrar AC-CFG-001 si ninguna de sus cláusulas pendientes es necesaria para esos contratos. Exijo evidencia individual y revisión independiente antes de marcar cada fila como done.» Evidencia: docs/evidence/config-env-rows.md. Registrada en representación del Owner por su autorización expresa: «Sí, autorizo explícitamente registrar las tres decisiones adicionales en owner-decisions.tsv» y «Registrar Q-CFG-37 y Q-CFG-38 conforme a las decisiones aprobadas». (Owner (instrucción en la sesión), 2026-11-28)

### Q-CFG-39 — `Display` de `Deploy` (`Deploy.toString`) con valores de variables de entorno

- **Estado:** aceptada
- **Evidencia:** `Deployer.scala:163` imprime la configuración, el dispatcher y el mailbox con sus valores; medido con el oráculo (Pekko 2.0.0, JDK 17): casos `co-0064`, `co-0065` (valor de entorno solo, parcial y anidado) y `co-0066` (sin variables).
- **Alternativas:** (a) Dejar `Display` como Pekko. (b) Ocultar en `Display` los valores de entorno, como diferencia sólo por seguridad.
- **Recomendación:** (b). Instrucción del Owner del 2026-11-28, registrada en `owner-decisions.tsv` (2026-11-28): «Autorizo redactar los secretos en Display de Deploy como diferencia semántica explícita respecto de Pekko por razones de seguridad. Condiciones: Reutilizá el mecanismo de protección de secretos de Config, evitando duplicar lógica. Conservá la procedencia sensible de los valores, incluyendo interpolaciones parciales y anidadas. No ocultes indiscriminadamente valores no sensibles. No modifiques los getters ni los valores efectivos utilizados por los actores. Registrá la decisión en owner-decisions.tsv, con alcance, justificación y evidencia. Incorporá pruebas de regresión mediante TDD. El oráculo debe reconocer exclusivamente esta diferencia aprobada. Cualquier otra divergencia debe seguir fallando.» Alcance: `Display` de `Deploy` imprime `<env variable>` en la configuración y en `dispatcher`, `mailbox` y router cuando salieron de la clave del mismo nombre de su configuración y contienen una variable de entorno; getters, valores efectivos y `render_concise` no cambian. Evidencia: `docs/evidence/config-env-redaction.md`. Clasificación: seguridad.
- **Filas afectadas:** AC-UTIL-002.5
- **Unidades afectadas:** CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** Redacción de secretos en Display de Deploy, diferencia semántica explícita respecto de Pekko por razones de seguridad. Instrucción: «Autorizo redactar los secretos en Display de Deploy como diferencia semántica explícita respecto de Pekko por razones de seguridad. Condiciones: Reutilizá el mecanismo de protección de secretos de Config, evitando duplicar lógica. Conservá la procedencia sensible de los valores, incluyendo interpolaciones parciales y anidadas. No ocultes indiscriminadamente valores no sensibles. No modifiques los getters ni los valores efectivos utilizados por los actores. Registrá la decisión en owner-decisions.tsv, con alcance, justificación y evidencia. Incorporá pruebas de regresión mediante TDD. El oráculo debe reconocer exclusivamente esta diferencia aprobada. Cualquier otra divergencia debe seguir fallando.» Alcance: Display de Deploy imprime <env variable> en su configuración y en dispatcher, mailbox y router leídos de la clave del mismo nombre. Justificación: seguridad. Evidencia: docs/evidence/config-env-redaction.md, cases/approved-differences.tsv, casos co-0064 a co-0066. Registrada en representación del Owner por autorización de la instrucción. (Owner (instrucción en la sesión), 2026-11-28)

### Q-DSP-10 — Apagados explícitos del sistema al terminar frente a la recreación del executor (S-B0)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:1093,1193 ; actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:245-304 ; actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala:52-63,135-139 ; actor-tests/src/test/scala/org/apache/pekko/dispatch/DispatcherShutdownSpec.scala:32-51 ; Rakka termination.rs:122, system.rs:421-427, deployment.rs:110-112 ; odd/tasks/dsp-001-s-b0-executor-recreation.md
- **Alternativas:** (a) hasta S-B2 los apagados al terminar siguen siendo definitivos (operación interna aparte; una tarea tras la terminación sigue rechazada, como hoy) y Dispatcher::shutdown pasa a ser el reutilizable de Pekko / (b) los apagados al terminar pasan a ser reutilizables ya en S-B0: una tarea tras la terminación recrea un pool que nada vuelve a apagar hasta S-B1/S-B2 (hilos vivos hasta soltar el sistema) / (c) fusionar S-B0, S-B0', S-B1 y S-B2 en un solo slice (supera 400 líneas)
- **Recomendación:** Sin decidir. Ninguna es paridad completa antes de S-B2: Pekko no apaga dispatchers al terminar, los recrea y los apaga con el shutdownAction (TaskRunOnClose). (a) no cambia nada observable hoy y no deja hilos vivos; su estado definitivo se retira en S-B2 al quitar las llamadas.
- **Filas afectadas:** AC-DSP-001 ; AC-DSP-016.1 ; AC-SCH-009
- **Unidades afectadas:** DSP ; SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Opción (a), aprobada sólo como decisión temporal de integración, no como autorización permanente de una divergencia: hasta S-B2 los apagados de dispatchers al terminar el sistema siguen siendo definitivos (Dispatcher::shutdown_for_good; una tarea tras la terminación sigue rechazada) y Dispatcher::shutdown es el reutilizable de Pekko. Su resolución definitiva es obligatoria antes de cerrar AC-DSP-001. (Owner (instrucción en la sesión), 2026-12-10)

### Q-DSP-11 — Momento de creación del primer executor y error al no poder crear sus hilos (S-B0)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala:52-63 ; actor/src/main/scala/org/apache/pekko/dispatch/ThreadPoolBuilder.scala:281 ; Rakka system_from_config.rs:208-236, deployment.rs:162-171 (ConfigurationException probada al crear)
- **Alternativas:** (a) el primer executor se sigue creando con el dispatcher (el ConfigurationException probado no cambia) y sólo las generaciones siguientes son perezosas; un fallo al crear una generación siguiente es un rechazo y la generación queda sin crear, de modo que el siguiente uso reintenta / (b) todas las generaciones perezosas como en Pekko: el fallo de hilos pasa de la creación del sistema o del despliegue al primer uso, como rechazo / (c) como (b) pero conservando el ConfigurationException en el primer uso
- **Recomendación:** Sin decidir. En Pekko la fábrica es ansiosa y el executor perezoso; la falta de hilos es un OutOfMemoryError de la JVM sin spec. (a) conserva la conducta probada hoy.
- **Filas afectadas:** AC-DSP-001 ; AC-SYS-001.2
- **Unidades afectadas:** DSP ; SYS
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Opción (a), aprobada sólo como decisión temporal de integración, no como autorización permanente de una divergencia: el primer executor se crea con el dispatcher (el ConfigurationException probado no cambia) y sólo las generaciones siguientes son perezosas; un fallo al crear una generación siguiente es un rechazo y el siguiente uso reintenta. Su resolución definitiva es obligatoria antes de cerrar AC-DSP-001. (Owner (instrucción en la sesión), 2026-12-10)

### Q-DSP-13 — Rechazo tipado del executor en ExecutionContext::execute, en actor_of y en los informes

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/execution_context.rs:31-41; crates/rakka-actor/src/actor/cell.rs (attach_child_made_by, register_for_execution); upstream/pekko actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala:317-350; criterio 5 del plan
- **Alternativas:** (a) tipo público RejectedExecution: lo devuelve execute, y actor_of lo devuelve como ActorError::Rejected con una clase más en ErrorClass / (b) actor_of devuelve Ok y el hijo queda registrado sin arrancar / (c) actor_of entra en pánico
- **Recomendación:** (a). Es lo que hace Pekko: el llamador recibe el fallo, el nombre sigue tomado y el hijo registrado. Añade un nombre de la JVM a ErrorClass, que el criterio 5 no permite sin autorización; desaparece con los demás antes del primer release (Q-X-66).
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** DSP
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (instrucción en la sesión), 2026-12-18)

### Q-DW-2 — Hooks de remote en DeathWatch: AddressTerminated, AddressTerminatedTopic y orden remoto→local

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala:133-163,217-264 ; actor/src/main/scala/org/apache/pekko/event/AddressTerminatedTopic.scala:30-72 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala:35-79,241-263 ; actor-tests/src/test/scala/org/apache/pekko/event/AddressTerminatedTopicBenchSpec.scala:25-62
- **Alternativas:** (a) conservar el hook is_local en el trait de ref y el topic sin uso local / (b) omitir el topic y el orden / (c) implementarlo completo con un provider simulado
- **Recomendación:** (a) mínimo: el trait de ref expone is_local y la celda mantiene los conjuntos watching/watchedBy con la lógica de suscripción, aunque sin remote nunca se suscriba [2026-10-31 cierre documental] Clasificación: arquitectura / exclusión de alcance (remote). Resuelto leyendo: sin proveedor remoto `hasNonLocalAddress` es siempre falso, no hay suscripción y `AddressTerminated` no se publica; el hook mínimo (is_local + conjuntos watching/watchedBy + suscripción) permite un remote futuro sin cambiar la celda. Consecuencia: ningún test funcional upstream (sólo el benchmark). Bloquea: `impl` de AC-DW-012 y el orden remoto→local de AC-DW-010. Puede avanzar: el resto de DW (el orden local es el único observable sin remote).
- **Filas afectadas:** AC-DW-010 ; AC-DW-012
- **Unidades afectadas:** DW
- **Origen:** classic-cell
- **Respuesta del Owner:** «Apruebo las cuatro recomendaciones.» Opción (a). «Autorizo la implementación mínima de is_local y los conjuntos de vigilancia. Preservá una arquitectura extensible para remoting, sin implementar infraestructura remota prematuramente ni introducir abstracciones innecesarias. No declares paridad remota ni cierres cláusulas que dependan de remoting todavía inexistente.» Registrada en representación del Owner por su instrucción: «Registrá las cuatro decisiones en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-30)

### Q-DW-3 — Igualdad de los mensajes custom de watchWith (con Box<dyn Any>)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala:122-131 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:203-205,220-223
- **Alternativas:** (a) watch_with generico con cota PartialEq + Any, iguales si coinciden el tipo y eq / (b) identidad del Arc / (c) otra relacion
- **Recomendación:** (a). Consecuencia: la igualdad de Scala entre tipos distintos (1 == 1L) no se reproduce. Q-X-3 no cubre la igualdad. Bloquea AC-DW-005.
- **Filas afectadas:** AC-DW-005
- **Unidades afectadas:** DW
- **Origen:** classic-cell
- **Respuesta del Owner:** aceptar (a): igualdad por tipo concreto y valor mediante PartialEq: watch_with<M: Any + PartialEq + Send + Sync>(ref, msg). Se aceptan explícitamente las diferencias derivadas de la semántica de igualdad de Rust respecto de Scala, incluida la ausencia de igualdad automática entre tipos numéricos diferentes y la obligación de implementar PartialEq. No se introducen conversiones dinámicas entre tipos, comparadores universales ni traits públicos adicionales sin necesidad demostrada. Registrada en owner-decisions.tsv en representación del Owner, con su autorización expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-DW-4 — Texto de los valores [Some(x)] en la IllegalStateException de watch / watchWith

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala:125-131
- **Alternativas:** (a) String y &str por valor, cualquier otro tipo por su nombre Rust, sin cotas nuevas (implementado provisionalmente) / (b) exigir Debug en watch_with / (c) omitir los valores del texto
- **Recomendación:** (a). Consecuencia: para tipos que no son cadenas el texto difiere de Pekko (toString del valor). Bloquea el cierre de AC-DW-005.
- **Filas afectadas:** AC-DW-005
- **Unidades afectadas:** DW
- **Origen:** classic-cell
- **Respuesta del Owner:** aceptar (a): en la IllegalStateException de watch / watchWith, String y &str se muestran por valor y cualquier otro tipo por su nombre Rust, sin cotas nuevas en la firma. Se acepta que para tipos que no son cadenas el texto difiera de Pekko (toString del valor). Evidencia: DeathWatch.scala:125-131 y caso ww-rejects del oráculo 2.0.0. Registrada en representación del Owner por su instrucción expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-DW-5 — Accesor público `dead` de DeathPactException

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Actor.scala:281-284 ; actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:239 ; crates/rakka-actor/src/actor/fault.rs ; crates/rakka-actor/src/actor/cell.rs
- **Alternativas:** (a) `Throwable::dead(&self) -> Option<&ActorRef>`, un campo privado que sólo fija el death pact del runtime y que entra en la igualdad / (b) carga tipada general en Throwable (struct público `DeathPactException { dead }` recuperado por downcast), reutilizable para las demás cargas de AC-SUP-017 / (c) sin accesor, conducta actual: la identidad sólo está en el texto del mensaje
- **Recomendación:** Recomendación inicial: (a). Decidida por el Owner (2026-11-28; owner-decisions.tsv): (b) con cambios, acotada a las necesidades reales de Pekko. Implementado según esa respuesta como carga tipada privada de Throwable con accesores (`dead()`; sin struct público ni downcast), que entra en la igualdad. Es la misma aserción que AC-SUP-017 A3
- **Filas afectadas:** AC-DW-007 ; AC-SUP-017
- **Unidades afectadas:** DW
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED WITH CHANGES, alternativa (b). Implementar una carga tipada que permita representar los datos específicos de las excepciones, incluyendo dead y originalCause cuando corresponda. Mantener una solución idiomática de Rust, acotada a las necesidades reales de Pekko. Evitar sistemas genéricos innecesarios, reflexión artificial de Java y duplicación de mecanismos existentes en Throwable. Verificar las consecuencias sobre DW-007, SUP-017, CELL-007.1 y CELL-007.4. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-DW-6 — Responsabilidad del formato de la traza NoStackTrace en logs: AC-EVT-017, no AC-DW-007

- **Estado:** aceptada
- **Evidencia:** actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:215-245 ; actor/src/main/scala/org/apache/pekko/event/Logging.scala:1164-1174
- **Alternativas:** (a) asignarlo exclusivamente a AC-EVT-017 / (b) mantenerlo también como condición de AC-DW-007
- **Recomendación:** Decidida por el Owner el 2026-11-28 (owner-decisions.tsv): (a). La revisión independiente (2026-11-28) concluyó que el sufijo de la traza en logs no es una cláusula de AC-DW-007: su contrato y su aserción A1 no dependen de él.
- **Filas afectadas:** AC-DW-007 ; AC-EVT-017
- **Unidades afectadas:** DW
- **Origen:** classic-cell
- **Respuesta del Owner:** Q-EVT-8 es responsabilidad exclusiva de AC-EVT-017 y no condiciona AC-DW-007; Q-EVT-8 sigue pendiente. Instrucción: «Acepto asignar Q-EVT-8 exclusivamente a AC-EVT-017 si la revisión demuestra que no es una cláusula necesaria de AC-DW-007. Cerrá AC-DW-007 cuando sus restantes cláusulas estén verificadas. Q-EVT-8 debe conservar su trazabilidad y permanecer pendiente.» La revisión independiente (2026-11-28) concluyó que el sufijo de la traza en logs no es una cláusula de AC-DW-007: su contrato y su aserción A1 no dependen de él. Registrada en representación del Owner por su autorización expresa: «Sí, autorizo explícitamente registrar las tres decisiones adicionales en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-28)

### Q-EVT-1 — Nombres de clase JVM en mensajes observables (dead letters, canales Debug, `class`/`interface`)

- **Estado:** aceptada
- **Evidencia:** DeadLetterListener.scala:123-137 (`Message [java.lang.Integer]`); EventStreamSpec.scala:395-423 (`channel class ...A`/`interface ...T`); toString de ActorRef `Actor[pekko://sys/path#uid]`.
- **Alternativas:** (a) usar `std::any::type_name` y declarar la diferencia; (b) tabla de nombres Pekko para tipos estándar (Integer, String) y type_name para el resto; (c) nombre configurable por tipo
- **Recomendación:** [Clasificación: divergencia funcional (texto observable)] (b) para tipos primitivos/estándar que los specs afirman (`java.lang.Integer`) y (a) para el resto; el texto exacto de specs portados se ajusta con una función `message_type_name`. Consecuencias observables: mensajes de dead letters, canales Debug y logSource/logClass de ActorLogging, LoggingReceive, system.log y LogSource usan el nombre de tipo elegido. Bloquea: la comparación textual exacta de AC-EVT-006/008/009/010/013.3/018/019; la lógica avanza con `message_type_name`.
- **Filas afectadas:** AC-EVT-006 ; AC-EVT-008 ; AC-EVT-009 ; AC-EVT-010 ; AC-EVT-013.3 ; AC-EVT-018 ; AC-EVT-019 ; AC-SYS-012
- **Unidades afectadas:** EVT
- **Origen:** classic-system
- **Respuesta del Owner:** aceptar, incluida la supresión de dead letters durante el shutdown terminante de 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-EVT-3 — Plantillas `{}` y varargs en LoggingAdapter

- **Estado:** aceptada
- **Evidencia:** Logging.scala:1520-1557; LoggingAdapterTest.java:55-90: hasta 4 argumentos o Array expandido; sufijo ` WARNING arguments left: N`.
- **Alternativas:** (a) métodos con `&[&dyn Display]` + macros `log_info!`; (b) sólo macros (no verificable con tests dinámicos); (c) `format!` nativo sin `{}` de Pekko
- **Recomendación:** [Clasificación: representación que conserva el contrato] (a): conserva el formato textual `{}` y el sufijo de argumentos sobrantes, con macros como azúcar. Consecuencias observables: el sufijo ` WARNING arguments left: N` y el límite de 4 argumentos. Bloquea: nada (puede decidirse al implementar AC-EVT-013.1).
- **Filas afectadas:** AC-EVT-013.1
- **Unidades afectadas:** EVT
- **Origen:** classic-system
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-EVT-11 — Propiedades de LogMarker: texto y orden de inserción en lugar de Map[String,Any]

- **Estado:** aceptada con cambios
- **Evidencia:** PR #690 (event/marker.rs:16-18, 49-52; AC-EVT-015). En Pekko 2.0.0 LogMarker(name, properties: Map[String, Any]) (Logging.scala:1700-1766) y su toString es LogMarker(<name>,Map(k -> v, ..)); un Map de Scala con más de 4 entradas es un HashMap cuyo orden no está garantizado. Rakka guarda las propiedades como Vec<(String, String)> en orden de inserción: los valores no texto pierden su tipo y el orden con más de 4 entradas puede diferir del de Pekko. Hoy sólo figura en comentarios de código.
- **Alternativas:** (a) propiedades de texto con orden de inserción (estado actual), diferencia documentada; (b) valores tipados (enum cerrado o Box<dyn Any> con registro de texto, relacionado con Q-EVT-10); (c) texto igual que Pekko sólo hasta 4 entradas y rechazar más
- **Recomendación:** (b) como objetivo; (a) provisionalmente para esta integración: el contrato observable por spec (nombre y pares en logs) se cumple para valores de texto; la diferencia sólo afecta a valores no texto y a más de 4 propiedades. AC-EVT-015 queda partial mientras esté abierta.
- **Filas afectadas:** AC-EVT-015
- **Unidades afectadas:** EVT
- **Origen:** classic-system
- **Respuesta del Owner:** Objetivo definitivo: valores tipados, alternativa (b). Autorizada provisionalmente, sólo para esta integración, la representación textual actual de las propiedades de LogMarker. El orden de inserción queda aceptado como divergencia explícita. Las claves duplicadas deberán reproducir la semántica de Pekko (la última asignación gana): pendiente de implementar. AC-EVT-015 permanece partial hasta completar los slices (valores tipados y claves duplicadas). (Owner (instrucción en la sesión), 2026-12-09)

### Q-EVT-13 — Causa de los loggers y nivel inválido en notify_log

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/event/logging.rs:69,73,89,101,145; crates/rakka-actor/src/event/marker.rs:115; plan (Domains, Logging)
- **Alternativas:** (a) la causa es &(dyn Error + 'static) y notify_log devuelve Result<(), UnsupportedLogLevel> / (b) lo mismo para la causa y LogLevel pasa a ser un enum cerrado / (c) notify_log entra en pánico
- **Recomendación:** (a). La causa ya está en el plan aceptado. (b) hace irrepresentable el caso, pero LogLevel deja de aceptar los enteros de Pekko y sus casos grabados con niveles inválidos salen del replay.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** EVT
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (instrucción en la sesión), 2026-12-18)

### Q-EVT-14 — El informe de un mensaje descartado por unstarted-push-timeout no genera otro informe

- **Estado:** aceptada
- **Evidencia:** upstream/pekko actor/src/main/scala/org/apache/pekko/actor/RepointableActorRef.scala:267-290 ; crates/rakka-actor/src/actor/repointable.rs (drop_after_lock_timeout) ; sondas contra Pekko 2.0.0 y Rakka en rakka-pending-2026-12-19/KCR-01-S1-R1/run-20261223T001954Z/results.tsv, fuera del repositorio: con plazo cero o negativo Pekko llega a StackOverflowError y Rakka abortaba el proceso; con 50 ms y un traspaso de 1 s, 18 informes; dos traspasos cruzados no terminan
- **Alternativas:** (a) contexto por hilo más tipo de evento: un evento de diagnóstico que vence durante el informe se descarta sin otro informe / (b) descartar por tipo, sin contexto / (c) contexto por hilo, sin mirar el tipo / (d) contexto por parámetro / (e) marca en la referencia / (f) profundidad máxima / (g) bucle en lugar de recursión / (h) dejar el informe en la cola del traspaso / (i) esperar el fin del traspaso
- **Recomendación:** (a), ratificada por el Owner como OQ-R-04. Consecuencia: un solo informe por mensaje descartado; el suscriptor cuyo traspaso dura más que la espera del informe no lo recibe y esa pérdida no se registra. Los mensajes ordinarios, las publicaciones independientes y los demás hilos conservan su informe completo.
- **Filas afectadas:** AC-REF-020
- **Unidades afectadas:** REF
- **Origen:** classic-system
- **Respuesta del Owner:** Texto literal del Owner (ratificación de OQ-R-04, KCR-01-S1b): «Ratifico OQ-R-04 con el texto íntegro de oq-r-04-decision.md y autorizo su implementación mediante KCR-01-S1b. Acepto expresamente la divergencia respecto de Pekko: el descarte de una notificación diagnóstica durante la generación de un informe de descarte no genera otro informe. Acepto también el límite documentado para diagnósticos publicados sincrónicamente por un mailbox de usuario dentro de ese contexto. No se suprimen sus entregas a otros suscriptores ni los informes de mensajes ordinarios. La estabilidad de Rakka prevalece sobre reproducir el desbordamiento de pila y los deadlocks de Pekko. Autorizo la excepción al límite agregado del PR #774, exclusivamente porque contiene dos slices independientes de hasta 400 líneas cada uno.» Texto ratificado (oq-r-04-decision.md §1): «**OQ-R-04 — El informe de un descarte no genera otro informe** (id propuesto en el registro: Q-EVT-14) Cuando un mensaje enviado a un `RepointableActorRef` en traspaso vence `pekko.actor.unstarted-push-timeout`, Rakka publica un `Warning` y envía un `DeadLetter` a `deadLetters`, igual que Pekko 2.0.0 (`RepointableActorRef.scala:267-290`). Mientras un hilo publica ese informe, si un evento de diagnóstico (`Warning`, `DeadLetter` o `SuppressedDeadLetter`) que ese mismo hilo entrega a una referencia en traspaso también vence el plazo, el evento se descarta para esa referencia y no se informa. Los demás suscriptores reciben el informe. La entrega del informe espera como máximo el plazo configurado, igual que en Pekko. La regla no alcanza a los mensajes ordinarios, a los eventos publicados fuera de un informe ni a lo que hacen otros hilos: su descarte se informa completo. Los plazos cero, negativos y positivos siguen siendo válidos. Diferencia autorizada: Pekko vuelve a informar cada descarte hasta que termina el traspaso o se agota la pila (`StackOverflowError`; en un hilo de dispatcher, `System.exit(-1)` por defecto). Rakka informa una sola vez. Un suscriptor cuyo traspaso dura más que la espera del informe no recibe ese informe, y su pérdida no se registra. Motivo: en Rust el desborde de pila aborta el proceso, y dos traspasos cruzados no terminan. La estabilidad de Rakka prevalece sobre reproducir ese defecto. Precedente: Q-REF-12. No decide: la recursión de un mailbox acotado lleno suscrito a `DeadLetter`, ni el código de usuario que envía mensajes nuevos desde su mailbox en respuesta a cada informe.» Origen: rakka-pending-2026-12-19/KCR-01-S1-R1/oq-r-04-decision.md (sha256 9a814c640b4961d50f0517efcf6e332be3b3bb81332e61cebd1b6f041b76b158) y KCR-01-S1b/ratification.md, fuera del repositorio. (Owner (instrucción en la sesión), 2026-12-22)

### Q-EVT-15 — Panic del Drop de un suscriptor que EventStream libera

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/event/mod.rs (deliver, unsubscribe); crates/rakka-actor/src/actor/cell.rs (drop_guarded); RED externo en rakka-pending-2026-12-19/KCR-01-S2/red-20261223T042444Z, fuera del repositorio; Pekko no tiene destructores que comparar
- **Alternativas:** (a) liberar fuera del mutex y aislar cada entrada con drop_guarded / (b) liberar todo y propagar después el primer panic al llamante
- **Recomendación:** (a). Ratificada por el Owner para KCR-01-S2 (2026-12-23), sin política global; no cubre panic=abort ni un panic al destruir el payload.
- **Filas afectadas:** AC-EVT-006
- **Unidades afectadas:** EVT
- **Origen:** classic-system
- **Respuesta del Owner:** Texto literal del Owner (ratificación de KCR-01-S2): «When publish or unsubscribe releases removed subscriber entries: No user destructor may execute while the subscribers mutex is held. Each removed entry must be released synchronously outside the mutex. Each release must be individually protected using the existing drop_guarded helper. An unwind panic from a destructor must not interrupt event delivery, propagate to the caller or render the EventStream unusable. Existing panic reporting must be preserved without changing the global panic hook. Remaining removed entries must still be released. I acknowledge the limitations regarding panic=abort and panics during destruction of panic payloads. This authorization is strictly scoped to KCR-01-S2. It does not establish a global panic suppression policy for Rakka.» Se adopta (a). (Owner (instrucción en la sesión), 2026-12-23)

### Q-FSM-4 — Estado inexistente: terminate sin context.stop(self)

- **Estado:** aceptada con cambios
- **Evidencia:** FSM.scala:882-884 (terminate sin stop) vs 869-878 (applyState hace stop) | Cierre 2026-10-31: Clasificacion: divergencia funcional (replicar un comportamiento que parece defecto) — la parte de incertidumbre sobre el comportamiento queda RESUELTA por lectura: FSM.scala:881-884 (makeTransition) llama `terminate(stay().withStopReason(Failure("Next state %s does not exist")))` sin `context.stop(self)`; `terminate` cancela timers, fija currentState al stay() con stopReason, ejecuta onTermination una vez y loguea el error; el actor sigue vivo procesando en el estado anterior, y el terminate de postStop ya no re-ejecuta onTermination. FSMActorSpec:170-186 solo afirma el log de error. No se ha ejecutado el oraculo (Java disponible es 11 y AGENTS.md pide 21); queda como confirmacion opcional.
- **Alternativas:** (a) replicar: el actor sigue vivo tras "Next state X does not exist"; (b) detenerlo tambien
- **Recomendación:** (a) replicar (paridad) y marcarlo como Q; confirmar contra el jar oficial con un escenario de oraculo antes de implementar. Consecuencias observables: (a) un FSM con estado destino inexistente sigue contestando mensajes tras el error; (b) onTermination se invoca con Failure y no se vuelve a invocar al parar. Bloquea AC-FSM-006.1 A1/A4 y AC-FSM-006.2 (A1 depende del orden de terminate); puede avanzar el resto de FSM. Solo hace falta el Owner para elegir replicar (recomendado) o detener el actor tambien.
- **Filas afectadas:** AC-FSM-006.1;AC-FSM-006.2
- **Unidades afectadas:** FSM
- **Origen:** classic-patterns
- **Respuesta del Owner:** aceptar (a) replicar. Condición: antes, grabar un escenario del oráculo contra 2.0.0 que lo confirme; si el oráculo contradice la lectura del código, gana el oráculo. (Owner (respuesta al lote 01), 2026-11-18)

### Q-IO-7 — IdGenerator DNS: entropía del SO con fallo propagado como Result, y ThreadLocalRandom servido por la misma entropía

- **Estado:** aceptada
- **Evidencia:** IdGenerator.scala:34-95 (nextId(): Short no falla; ThreadLocalRandom/SecureRandom de la JVM); IdGeneratorSpec.scala:26-38 (solo rango)
- **Alternativas:** (a) EntropySource inyectable; OsEntropy con getrandom; thread-local-random y secure-random usan la entropía del SO y next_id devuelve Result<u16, EntropyError>; enhanced-double-hash con inicialización fallible y next_id infalible tras sembrar; (b) PRNG propio por hilo sin Result (descartada: no se implementa un CSPRNG ni un fallback débil); (c) sin entropía del SO
- **Recomendación:** (a), autorizada directamente por el Owner el 2026-12-02 (registrada en owner-decisions.tsv el 2026-12-09). Diferencias observables: Rakka puede devolver EntropyError (Pekko nunca falla); thread-local-random cuesta una llamada al SO por id y no es un PRNG por hilo. El contrato de Pekko (rango, seguridad entre hilos) se conserva. enhanced-double-hash no es criptográfico aunque su semilla lo sea.
- **Filas afectadas:** AC-IO-009.7
- **Unidades afectadas:** IO
- **Origen:** classic-io-ser
- **Respuesta del Owner:** Registrada el 2026-12-09, por instrucción del Owner, la autorización original del 2026-12-02 (evidencia literal: rakka-evidence-archive/2026-12-09-q-io-7-owner-authorization.md), exclusivamente dentro de su alcance: el error de obtención de entropía se propaga con Result (EntropySource inyectable; OsEntropy con getrandom; sin panic, unwrap ni expect, sin valores centinela, sin fallback silencioso, sin reintentos ilimitados, sin CSPRNG propio; tratamiento explícito del envenenamiento del Mutex); thread-local-random usa también la entropía del sistema operativo, con la diferencia de implementación, rendimiento y concurrencia documentada y sin afirmar equivalencia completa; enhanced-double-hash no se declara criptográficamente seguro. AC-IO-009.7 sigue partial hasta el oráculo diferencial semillado de EnhancedDoubleHash (slice de seguimiento obligatorio). (Owner (instrucción en la sesión), 2026-12-02)

### Q-MBX-5 — Aislamiento de tipos de mensajes de sistema vs. usuario en el mailbox (lista de sistema CAS + deadLetterMailbox)

- **Estado:** aceptada
- **Evidencia:** Mailbox.scala:340-354,454-503 (cola de sistema = lista enlazada LIFO con CAS; `systemDrain` la invierte a EarliestFirst; centinela NoMessage tras cleanUp); Mailboxes.scala:54-72; Mailbox.scala:289-333 (sistema siempre antes que usuario)
- **Alternativas:** (a) cola de sistema separada Treiber-stack o Mutex<Vec> invertido al drenar; (b) canal único con prioridad
- **Recomendación:** [Clasificación: arquitectura] (a) conservar dos colas (sistema y usuario); la de sistema es un stack Treiber o Mutex<Vec> invertido al drenar; el sistema siempre se drena entero antes de cada mensaje de usuario y tras cada mensaje. Consecuencia observable: ningún mensaje de usuario se procesa con un mensaje de sistema pendiente. No bloquea; puede avanzar AC-MBX-001/002/003/021.
- **Filas afectadas:** AC-MBX-001,AC-MBX-002,AC-MBX-003
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a) con `Mutex<Vec>` invertido al drenar: la cola de mensajes de sistema es FIFO observable (más antiguo primero), con centinela de cierre y sin `unsafe`; preserva las invariantes de Pekko 2.0.0 (el sistema se drena entero antes de cada mensaje de usuario y tras cada uno; un mensaje de sistema enviado después de la terminación va al `deadLetterMailbox`). Las carreras se validan con el oráculo JVM y pruebas concurrentes. No aprueba Q-MBX-1, Q-MBX-2 ni Q-MBX-3. (Owner (instrucción en la sesión), 2026-11-20)

### Q-MBX-6 — Modelo de ejecución del mailbox (hilo + ForkJoinTask vs. tarea async): tareas por turno, fairness y `throughput`

- **Estado:** aceptada
- **Evidencia:** Mailbox.scala:230-280; Dispatcher.scala:42-160; DispatcherActorSpec.scala:84-141 (equidad: throughput=101 con 1 hilo; throughput=2 con deadline 100 ms); DispatcherActorsSpec.scala:44-69
- **Alternativas:** (a) tarea tokio por mailbox que procesa N mensajes y hace yield_now; (b) pool propio work-stealing; ver Q-X-4
- **Recomendación:** [Clasificación: arquitectura, subordinada a Q-X-4] Si Q-X-4 elige (A) pools de hilos propios: el turno de mailbox es un trabajo del pool, igual que en Pekko (paridad total de throughput/equidad). Si se elige un runtime async: (a) tarea por mailbox que procesa N mensajes y hace yield_now (el throughput pasa a ser el número máximo de mensajes por poll). Consecuencia observable: en ambos casos se conserva "máx max(throughput,1) mensajes por turno y corte por deadline". Bloquea la implementación de AC-MBX-002 y AC-DSP-002/003 hasta decidir Q-X-4; el diseño del runner con reloj inyectable puede avanzar.
- **Filas afectadas:** AC-MBX-002,AC-DSP-002,AC-DSP-003
- **Unidades afectadas:** MBX,DSP
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (b): pool de hilos propio, coherente con Q-X-4 (A); el turno de mailbox es un trabajo del pool; `throughput` y `throughput-deadline-time` son configurables por dispatcher; se introduce un reloj inyectable para pruebas deterministas. No aprueba Q-MBX-1, Q-MBX-2 ni Q-MBX-3. (Owner (instrucción en la sesión), 2026-11-20)

### Q-MBX-8 — Ventana de cierre del mailbox: mensaje de un emisor que ya leyó el mailbox y encola tras `cleanUp` (varado) vs. dead letter

- **Estado:** aceptada
- **Evidencia:** Dispatcher.scala:80-84 (`dispatch` lee `receiver.mailbox`, luego `enqueue`, sin comprobar cierre); AbstractDispatcher.scala:279-285 (`unregister`: `swapMailbox` → `becomeClosed` → `cleanUp`); Mailbox.scala:354-368; docs message-delivery-reliability.md:315-321 (entrega a dead letters «best-effort; may fail even within the local JVM (e.g. during actor termination)»). Oráculo JVM (docs/evidence/mailbox-oracle.md): CC-05 (forzado: varado) y CC-05a (forzado: dead letter); experimento natural `oracle/run.sh mailbox-stress`: 4 mensajes varados en 4 de 93 000 ensayos (111,6 M envíos), contabilidad exacta
- **Alternativas:** (a) replicar: la cola vieja no comprueba el cierre y el mensaje queda varado; (b) cerrar la ventana: comprobar `closed` y encolar de forma atómica, de modo que el mensaje siempre sea dead letter (el piloto actual ya lo hace bajo `Mutex`); (c) aceptar el conjunto {recibido, dead letter, varado} en el oráculo para el emisor en vuelo, sin imponer orden donde Pekko no lo garantiza
- **Recomendación:** [Clasificación: carrera upstream sin garantía contractual] Implementar (b) y validar con (c): el oráculo acepta {recibido, dead letter, varado} para el emisor en vuelo y Rust sólo produce un subconjunto (nunca procesa tras el cierre, nunca duplica, nunca pierde un mensaje enviado con happens-before anterior al cierre). No replicar (a): ningún contrato lo exige y degrada la depuración con dead letters. Consecuencia observable: Rust nunca deja varado ese mensaje; Pekko lo deja varado una vez cada ~2,8·10^7 envíos en el experimento
- **Filas afectadas:** AC-MBX-003
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (b)+(c): Rust implementa un protocolo de cierre que impide el mensaje varado de CC-05 (el mensaje siempre es dead letter); el oráculo JVM acepta los resultados concurrentes que Pekko permite en esa carrera (incluido el varado), y sólo en ese escenario caracterizado: no admite duplicación, procesamiento posterior al cierre ni pérdida de un mensaje con garantía de entrega aplicable. Evidencia: CC-05/CC-05a y `oracle/run.sh mailbox-stress` (docs/evidence/mailbox-oracle.md). (Owner (instrucción en la sesión), 2026-11-20)

### Q-MBX-9 — Arquitectura del mailbox Rust (ADR-0001, opción B): estado atómico separado de las colas de sistema y usuario

- **Estado:** aceptada
- **Evidencia:** docs/adr/0001-mailbox-model.md §2-§4 (D1-D7); Mailbox.scala:40-56,125-237 (estado como entero con CAS) y :454-527 (cola de sistema separada); piloto: `Mutex<MbState>` único en cell.rs:29-35
- **Alternativas:** (A) conservar `Mutex<MbState>` y sólo añadir una cola abstracta; (B) separar `MailboxStatus` (atómico, misma codificación que Pekko), cola de sistema con centinela de cierre y `trait MessageQueue` para la cola de usuario; (C) mailbox como tarea async (contradice Q-X-4 A)
- **Recomendación:** (B): permite colas acotadas bloqueantes sin bloquear bajo el lock del consumidor (D4) y fija las transiciones probadas por el oráculo (ST-01…08, CC-01…05a). (A) sólo como paso intermedio; (C) descartada
- **Filas afectadas:** AC-MBX-001,AC-MBX-002,AC-MBX-003
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (B): estado del mailbox separado de las colas de sistema y de usuario (ADR-0001). No aprueba Q-MBX-1, Q-MBX-2, Q-MBX-3, Q-MBX-5 ni Q-MBX-6. (Owner (instrucción en la sesión), 2026-11-20)

### Q-MBX-10 — Secuencia incremental de 10 PR del mailbox (ADR-0001 §6)

- **Estado:** aceptada
- **Evidencia:** docs/adr/0001-mailbox-model.md §6; PR 1 integrado en #295 (oráculo JVM)
- **Alternativas:** (a) la secuencia del ADR (oráculo → `MailboxStatus` → `MessageQueue` → estado atómico + cola de sistema → `deadLetterMailbox` → dispatcher con throughput/deadline → acotadas → deque/prioridad → control-aware → `Mailboxes`); (b) otro orden o un único PR grande
- **Recomendación:** (a): cada PR ≤400 líneas, ninguno rompe el piloto y los PR 4-10 quedan condicionados a las decisiones Q-MBX pendientes que cada uno cita (Q-MBX-5 y 6 para los PR 4-6; Q-MBX-1/2/3 para los PR 7-10)
- **Filas afectadas:** AC-MBX-001,AC-MBX-002,AC-MBX-003
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a): la secuencia de 10 PR del ADR-0001 §6. Los PR 4-10 siguen condicionados a las decisiones Q-MBX pendientes que cada uno cita. (Owner (instrucción en la sesión), 2026-11-20)

### Q-MBX-12 — Selección de mailbox por id: registro programático mínimo (`Settings.mailboxes`), ids `bounded`/`bounded-capacity:N` y override de los ids integrados

- **Estado:** aceptada
- **Evidencia:** Oráculo MBX-ID-01..03 (Pekko 2.0.0, JDK 17, dos ejecuciones idénticas): un id de config (`NonBlockingBoundedMailbox` capacidad 2 y 4) da a cada actor su cola, dos actores con el mismo id tienen colas separadas; un id inexistente hace fallar `actorOf` en la llamada con `ConfigurationException` ("configuration problem while creating [path] with dispatcher [...] and mailbox [id]", causa "Mailbox Type [id] not configured"), sin crear el actor y liberando el nombre. Fuente: `Mailboxes.scala:105,157-200,214-230`, `ActorRefProvider.scala:690-725`, `Children.scala:279-350`.
- **Alternativas:** (a) registro programático en `Settings` (sin FQCN ni HOCON, coherente con Q-X-2 y Q-CFG-9 (c)); el id `unbounded` es siempre `UnboundedMailbox` y `pekko.actor.default-mailbox` lo es salvo que se registre otro tipo; `bounded` y `bounded-capacity:N` fallan como no configurados hasta Q-MBX-1; (b) esperar al sistema de configuración completo y resolver ids por HOCON; (c) además de (a), resolver ya `bounded-capacity:N` con un BoundedMailbox bloqueante (requiere Q-MBX-1)
- **Recomendación:** (a) Registro programático en `Settings.mailboxes` (sin FQCN ni HOCON; Q-X-2 y Q-CFG-9 (c)). IDs soportados: `unbounded` (siempre `UnboundedMailbox`, como en Pekko), `pekko.actor.default-mailbox` (`UnboundedMailbox` salvo que se registre otro tipo; sólo afecta a la selección explícita: un actor sin selección sigue creando `UnboundedMailbox`) y cada id registrado con `Mailboxes::register`. IDs temporalmente NO soportados: `bounded` y `bounded-capacity:N`, que Pekko resuelve a `BoundedMailbox` (bloqueante); aquí dan `ConfigurationException "Mailbox Type [id] not configured"` y dependen de Q-MBX-1 (BoundedMailbox bloqueante y push timeout). Limitaciones: la causa del error se guarda como texto (`ActorError` no tiene `source()`); el id de dispatcher del mensaje es fijo (`pekko.actor.default-dispatcher`) hasta que `Props` pueda elegir dispatcher; `Deploy.mailbox` no interviene en la creación. Tareas para eliminar las divergencias: (1) tras Q-MBX-1, resolver `bounded` y `bounded-capacity:N` en `Mailboxes::lookup` con casos de oráculo; (2) que los actores sin selección consulten `pekko.actor.default-mailbox`; (3) cablear `Deploy.mailbox` y el id de dispatcher en `attach_child`; (4) conservar la causa tipada con `source()`; (5) ids por configuración HOCON (Q-CFG). No toca `requirements` (Q-MBX-2). Sigue `proposed`; AC-MBX-014 permanece `partial`.
- **Filas afectadas:** AC-MBX-014
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a) exclusivamente como LIMITACIÓN TEMPORAL de la migración, no como paridad completa: registro programático en `Settings.mailboxes` (sin FQCN ni HOCON); ids soportados `unbounded` (siempre `UnboundedMailbox`), `pekko.actor.default-mailbox` (`UnboundedMailbox` salvo que se registre otro tipo; sólo rige la selección explícita) y los ids registrados; `bounded` y `bounded-capacity:N` no se soportan hasta resolver Q-MBX-1 (dan `ConfigurationException "Mailbox Type [id] not configured"`); el id de dispatcher del mensaje de error es fijo (`pekko.actor.default-dispatcher`) y la causa se guarda como texto. AC-MBX-014 permanece `partial`. Las divergencias se eliminan con las tareas de `docs/evidence/mailbox-id-selection/follow-ups.md`. No aprueba Q-MBX-1, Q-MBX-2 ni Q-MBX-3. (Owner (instrucción en la sesión), 2026-11-24)

### Q-MBX-13 — Requisitos de cola del actor (`RequiresMessageQueue`): `MessageQueueSemantics` abierto, declarado por el tipo del actor, con tabla de bindings en `Mailboxes` (sólo selección)

- **Estado:** aceptada
- **Evidencia:** Oráculo MBX-REQ-01..03 y sonda con 11 escenarios (Pekko 2.0.0, JDK 17): el actor con requisito recibe el mailbox enlazado en `pekko.actor.mailbox.requirements` y no el default; un requisito sin binding hace fallar `actorOf` con `ConfigurationException "Mailbox Mapping for [interface T] not configured"`; el id del Props o del Deploy gana al requisito; el id vacío lo deja actuar. `Mailboxes.scala:76-96,110,117-130,157-212`; `ActorMailboxSpec.scala:224-234` (marcador de usuario `MCBoundedMessageQueueSemantics`).
- **Alternativas:** (a) `MessageQueueSemantics` identificado por el nombre de clase de su marcador (conjunto abierto), declarado con `Actor::required_message_queue()` (función asociada al tipo; `Props::new` la captura) y tabla programática `Mailboxes::bind_requirement` inicializada con la fila unbounded de `reference.conf`; (b) tipo marcador con `TypeId`: sin colisiones de nombres entre crates, pero la tabla exige registrar tipos en ejecución y el mensaje no reproduce el nombre JVM; (c) enum cerrado: descartada, el spec de Pekko usa marcadores de usuario.
- **Recomendación:** (a), implementada en borrador (Slice 3). API pública nueva: `MessageQueueSemantics` (`UNBOUNDED`, `BOUNDED`, `new(nombre)`), `Actor::required_message_queue`, `Mailboxes::{bind_requirement, lookup_by_queue_type, UNBOUNDED_QUEUE_BASED_ID}`, `MessageQueueSemantics::MESSAGE_QUEUE` y `Settings::mailbox_requirement` (requisito del dispatcher por defecto). Limita la extensibilidad: la identidad es un `&'static str`, dos crates pueden chocar si eligen el mismo nombre. No cubre `ProducesMessageQueue` ni `verifyRequirements` (Slice 4), los dispatchers elegibles por `Props` (el requisito sólo existe para el dispatcher por defecto, `Settings::mailbox_requirement`) ni el `mailbox-type` propio del dispatcher, la tabla por HOCON ni los bindings por defecto de bounded/deque/control-aware (necesitan sus mailboxes, Q-MBX-1). Concreta la parte de selección de Q-MBX-2; no la acepta. AC-MBX-013/014 siguen `partial`.
- **Filas afectadas:** AC-MBX-013,AC-MBX-014
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a) con las limitaciones documentadas en `docs/evidence/mailbox-requirements/q-mbx-13.md`: `MessageQueueSemantics` como conjunto abierto identificado por nombre de clase, declarado con `Actor::required_message_queue()`, tabla programática `Mailboxes::bind_requirement` y requisito del dispatcher por defecto `Settings::mailbox_requirement`. Los requisitos personalizados usan un nombre cualificado (`crate.modulo.Marcador`) y el riesgo de colisión entre crates queda aceptado. `Settings::mailbox_requirement` es un cambio de compatibilidad de código fuente para quien construye `Settings` con un literal sin `..Default::default()`. La selección se separa de la verificación de capacidades (`ProducesMessageQueue` y `verifyRequirements`, Slice 4). Pendientes: tabla `pekko.actor.mailbox.requirements` y `mailbox-requirement` por HOCON, y las filas de la tabla distintas de unbounded. No aprueba Q-MBX-2, que sigue `proposed`; AC-MBX-013 y AC-MBX-014 siguen `partial`. (Owner (instrucción en la sesión), 2026-11-24)

### Q-MBX-14 — Capacidades de cola: `ProducedQueue` (declaradas por el `MailboxType`) y `MessageQueue::satisfies` (efectivas), con el subtipado entre marcadores listado por el tipo (sólo verificación)

- **Estado:** aceptada con cambios
- **Evidencia:** Oráculo MBX-CMP-01..03 y MBX-GRD-01 y sondas (Pekko 2.0.0, JDK 17): `verifyRequirements` compara `requirement.isAssignableFrom(T)` de `ProducesMessageQueue[T]` (mensaje con `class`/`interface`), con el requisito del dispatcher antes que el del actor y el fallback al binding del dispatcher también ante un fallo de verificación; `Dispatch.init` vuelve a comprobar la cola realmente creada sólo si el tipo es `ProducesMessageQueue` y el actor requiere un tipo, y retrasa el fallo a `Create`. `Mailboxes.scala:137-153,157-204`; `Dispatch.scala:78-103`; `ActorRefProvider.scala:318-345,543-606`.
- **Alternativas:** (a) `ProducedQueue {nombre de clase, semánticas que satisface}` declarado con `MailboxType::produced_queue` (por defecto `PLAIN`: sólo `MessageQueue`) y capacidades efectivas con `MessageQueue::{satisfies, class_name}`; el tipo lista toda la cadena de marcadores que su cola extiende, de modo que `MessageQueueSemantics` sigue abierto (Q-MBX-13); (b) derivar el subtipado de una relación `extends` en `MessageQueueSemantics`: cambiaría su identidad y exige modificar Q-MBX-13 (descartada sin consultar al Owner); (c) trait por marcador al estilo Java: descartada (jerarquía artificial).
- **Recomendación:** (a), implementada en borrador (Slice 4, PRs #362-#367). API pública nueva: `ProducedQueue`, `MailboxType::produced_queue`, `MessageQueue::{satisfies, class_name}` (métodos con valor por defecto, no rompen a quien ya implementa los traits). Límites: el tipo que lista mal sus marcadores se rechaza o acepta mal sin que el compilador lo vea; la clase del actor y de la cola en los mensajes son rutas de tipo Rust (no nombres JVM; el arnés los normaliza sólo en los casos grabados); `Props::with_mailbox(tipo)` (API sin equivalente en Pekko) no se verifica; el error de `ActorSystem.create` ante un guardián incompatible (en Pekko, por el timeout de arranque de los loggers) no se reproduce. No acepta Q-MBX-2.
- **Filas afectadas:** AC-MBX-013,AC-MBX-014
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar con cambios: Acepto la alternativa (a), incluyendo ProducedQueue::class_name como API pública. Acepto la representación abierta de capacidades declaradas y efectivas, manteniendo Q-MBX-13 sin modificaciones. El fallback de MessageQueue::satisfies cuando devuelve None queda aceptado exclusivamente como limitación temporal de compatibilidad, no como contrato definitivo ni como paridad con Pekko. Registrá como deuda funcional: Verificación efectiva cuando satisfies devuelve None; Verificación de Props::with_mailbox(tipo); Divergencia durante la creación del ActorSystem ante guardianes incompatibles. No resuelvas estas deudas ahora ni amplíes la pila. Q-MBX-2 permanece proposed. Q-MBX-15 permanece pendiente de decisión independiente. (Owner (instrucción en la sesión), 2026-11-26)

### Q-MBX-15 — Cómo se llega a `enqueueFirst` desde una cola de mailbox: `MessageQueue::as_deque` y el trait `DequeBasedMessageQueue`

- **Estado:** aceptada
- **Evidencia:** Mailbox.scala:600-622 (Pekko 2.0.0): `DequeBasedMessageQueueSemantics.enqueueFirst`; Stash.scala hace match sobre ese trait. Rust no hace downcast de `dyn MessageQueue`. Oráculo MBX-DQ-01.
- **Alternativas:** (a) `MessageQueue::as_deque() -> Option<&dyn DequeBasedMessageQueue>` (por defecto `None`); (b) `enqueue_first` con valor por defecto en `MessageQueue`; (c) downcast con `Any`
- **Recomendación:** (a): una cola que no es deque no puede aceptar el envelope en silencio, y un tipo de usuario puede implementar el trait
- **Filas afectadas:** AC-MBX-011
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a): MessageQueue::as_deque() -> Option<&dyn DequeBasedMessageQueue>, con None por defecto. Registrada en owner-decisions.tsv en representación del Owner, con su autorización expresa. No aprueba Q-MBX-2, que sigue propuesta. (Owner (instrucción en la sesión), 2026-11-26)

### Q-MBX-16 — El `within(30.seconds)` del ping-pong patológico mide rendimiento: ¿gate o medición aparte?

- **Estado:** aceptada con cambios
- **Evidencia:** MailboxConfigSpec.scala:322-329 (Pekko 2.0.0). El tiempo depende de la carga: 7-24 s en ejecuciones instrumentadas y 30,5 s con QoS de fondo, con todos los mensajes entregados y ninguna ventana de 1 s sin entregas; una ejecución de 140 s de los tests nuevos entregó todo, pero sus pausas no se midieron (docs/evidence/mailbox-single-consumer.md).
- **Alternativas:** (a) tests por defecto SIN NINGUNA cota superior de duración (muestrean cada 10 s y fallan si no hubo entregas; un cuelgue se informa a los 10-20 s aprox.) y los 30 s en tests `#[ignore]`; (b) los 30 s como gate; (c) (a) más cambiar la espera de `ThreadPool` y reevaluar (b)
- **Recomendación:** (a), implementada provisionalmente; una regresión de rendimiento sin cuelgue ya no hace fallar los gates, y como el gate `test` no fija timeout, una ejecución degradada pero con avance lo detiene en lugar de hacerlo fallar
- **Filas afectadas:** AC-MBX-006
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** ACCEPTED, opción (c), con condiciones. La exclusión del límite de 30 segundos del gate habitual es provisional. El criterio original de Pekko debe conservarse. Investigar y corregir la contención del ThreadPool mediante TDD, con mediciones antes y después. Las pruebas de rendimiento no deben quedar permanentemente ignoradas. Reevaluar la reincorporación del límite de 30 segundos al gate después de corregir el ThreadPool. La política definitiva de rendimiento requiere aprobación del Owner. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-MBX-17 — Qué fallos de la cola del usuario se atrapan al enviar y durante un turno

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-171 ; actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:875-897 ; actor/src/main/resources/reference.conf:90 ; crates/rakka-actor/src/actor/cell.rs
- **Alternativas:** (a) atrapar todo panic o Throwable desenrollado / (b) imitar a Pekko: dejar escapar los fatales al enviar y, en un turno, terminar el proceso (default) o el sistema
- **Recomendación:** (a), implementada provisionalmente. Consecuencia: el default de Pekko es `pekko.jvm-exit-on-fatal-error = on` (reference.conf:90): un error fatal en un hilo del pool durante un turno termina la JVM (`System.exit(-1)`); sólo con `off` se llama `terminate()`. Al enviar, el fatal llega al emisor. Rakka lo informa y sigue funcionando
- **Filas afectadas:** AC-CELL-030 ; AC-MBX-002
- **Unidades afectadas:** CELL ; MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (instrucción en la sesión), 2026-12-18)

### Q-MBX-22 — Identidad de referencia de Envelope

- **Estado:** aceptada
- **Evidencia:** actor/Stash.scala:177-188,253-281 ; dispatch/AbstractDispatcher.scala:35-56 ; dispatch/Mailbox.scala:618-621
- **Alternativas:** (a) cambiar la API de Envelope en lo necesario para conservar una identidad intrinseca (constructor publico y representacion privada); (b) no conservar la identidad
- **Recomendación:** [Clasificacion: adaptacion Rust] (a). La construccion mediante literal y la desestructuracion exhaustiva de Envelope dejan de compilar fuera del modulo que define Envelope.
- **Filas afectadas:** AC-MBX-016
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Texto del Owner (copia literal): «Decisiones Owner PR-02a: D1 AUTORIZADA; D2 AUTORIZADA; D3 PENDIENTE. Continuemos con el primer RED autorizado.» Alcance de D1: "the necessary Envelope API change to preserve intrinsic envelope identity". (Owner (instrucción en la sesión), 2026-12-15)

### Q-MBX-23 — API pública del Stash Classic y texto del Envelope en el doble stash

- **Estado:** aceptada con cambios
- **Evidencia:** upstream/pekko actor/src/main/scala/org/apache/pekko/actor/Stash.scala:160-173,181-186,226,244-251,270-276 y dungeon/DeathWatch.scala:125-131; registro original en 34b29082 (rama preservada slice/mbx-016-stash-core); Q-MBX-24; Q-DW-4; Q-EVT-10
- **Alternativas:** (a) ActorContext::stash y unstash_all, y el doble stash lanza un Throwable con fault::throw, sin StashError ni Result / (b) el texto del Envelope muestra String y &str por valor y los demás tipos por su nombre Rust, con el formato Envelope(<mensaje>,<sender>) de Pekko
- **Recomendación:** (a) queda sustituida por Q-MBX-24: los dos métodos siguen y el doble stash devuelve StashError::AlreadyStashed. (b) sigue vigente y vale sólo para el texto del Envelope del Stash: tipos estándar (enteros, flotantes, bool, char, ()) por su nombre Rust y el marcador <message without text> para los demás, porque el mensaje llega borrado (Arc<dyn Any>). Q-DW-4 y Q-EVT-10 no cambian.
- **Filas afectadas:** AC-MBX-016
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba con (a) sustituida y (b) vigente. «Q-MBX-23(a) is superseded by Q-MBX-24.» «Preserve Q-MBX-23(b) and its authorized diagnostic policy.» Texto vigente de (b), del 2026-12-17: «(b) Exception rendering: - Extend the accepted Q-DW-4 rendering approach exclusively to Stash envelope message rendering. - Preserve string values and use Rust type names for other message types where JVM representation is not reproducible. - Preserve the surrounding Pekko exception format and sender representation. - Record this as an explicit, narrowly scoped Rust adaptation. - Do not change Q-EVT-10 or unrelated event rendering.» Elección del Owner del 2026-12-17 para los tipos no cadena: A (tipos std por su nombre Rust, un marcador fijo para los demás). Registro original: 34b29082. (Owner (instrucción en la sesión), 2026-12-18)

### Q-MBX-24 — Stash con errores tipados y sin envelope nulo

- **Estado:** aceptada
- **Evidencia:** docs/en|es/adr/0002-native-failure-model.md; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/Stash.scala:181-186,244-251 y ActorCell.scala:450,578,738; worktree rakka-wt-mbx-016-stash-core en 5fa182bf (decisión anterior del Stash registrada en 34b29082)
- **Alternativas:** (a) ActorContext::stash devuelve Result<(), StashError> con NoCurrentMessage y AlreadyStashed, StashError no es exhaustivo, unstash_all no devuelve error sobre un deque no acotado y no se modela el envelope nulo; mb-0054 se graba en la JVM y queda como diferencia autorizada / (b) igual, con un tipo de contexto que sólo existe dentro de receive / (c) conservar throw y Option<Envelope>
- **Recomendación:** (a). Sustituye la parte (a) de Q-MBX-23 y la elección de Option<Envelope> en la sesión; conserva su parte (b), el texto del envelope. (b) cambia 320 firmas e impide apartar el mensaje fallido desde preRestart, que Pekko permite. El worktree y su evidencia no se tocan. Q-MBX-23 está registrada con (a) sustituida por esta decisión y (b) vigente.
- **Filas afectadas:** AC-MBX-016; AC-MBX-017
- **Unidades afectadas:** MBX
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a). «Approve the explicit null-envelope divergence under Q-MBX-24.» «Preserve all original JVM oracle recordings.» «Resume functional Stash development immediately after NF-2 is integrated and its prerequisites are satisfied.» Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-12-18)

### Q-PATH-1 — Cómo ordenar listas de Address con un comparador que no es orden total

- **Estado:** aceptada
- **Evidencia:** Address.scala:135-145; plan AC-PATH: slice::sort_by puede entrar en pánico en Rust >= 1.81 si detecta un orden no total y puede diferir de List.sort de Java (CMPA-17).
- **Alternativas:** (a) sólo `pekko_compare` y documentar el límite; (b) función que reproduce el TimSort de Java; (c) desempate `None < Some` con `Ord` (contradice la decisión del Owner).
- **Recomendación:** (a) hasta que haya un consumidor (cluster). [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA/divergencia funcional acotada (orden no total). Consecuencias observables: ordenar listas de Address con el comparador de Pekko puede diferir de List.sort. Bloquea: nada hasta que exista un consumidor (cluster); puede avanzar: AC-PATH-002 con pekko_compare.
- **Filas afectadas:** AC-PATH-002
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-PATH-2 — Surrogate suelto en el mensaje de validación de nombres

- **Estado:** aceptada
- **Evidencia:** ActorPath.scala:107-113: para `x🙂` Pekko informa `illegal character [\uD83D] at position: 1` (VAL-23); un String de Rust no puede contener un surrogate suelto.
- **Alternativas:** (a) U+FFFD (`from_utf16_lossy`); (b) `?`; (c) el carácter completo; (d) guardar el mensaje en UTF-16.
- **Recomendación:** (a); la posición sigue siendo el índice UTF-16. [Cierre documental 2026-10-31] Clasificación: DIVERGENCIA FUNCIONAL menor inevitable (String de Rust no contiene surrogates sueltos). Consecuencias observables: sólo el texto del mensaje de error de nombres con surrogates sueltos. Bloquea: AC-PATH-008 (cierre; VAL-22/23 pendientes); puede avanzar: el resto.
- **Filas afectadas:** AC-PATH-008
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar lo implementado: message() muestra U+FFFD y message_utf16() es exacto (el sustituto suelto de Pekko). (Owner (respuesta al lote 01), 2026-11-18)

### Q-PATH-3 — Valor de hashCode de Address y ActorPath

- **Estado:** aceptada
- **Evidencia:** Address.scala:77-79 (MurmurHash3.productHash), ActorPath.scala:469-479 (hash por niveles). Rust sólo expone `Hash`.
- **Alternativas:** (a) no reproducir el valor; (b) `pekko_hash_code() -> i32` idéntico.
- **Recomendación:** (a); (b) si alguna unidad lo necesita. [Cierre documental 2026-10-31] Clasificación: representación; depende del hash de Scala (ver Q-UTIL-14). Bloquea: nada.
- **Filas afectadas:** AC-PATH-001, AC-PATH-014
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-PATH-4 — `null` de Java en Address/ActorPath

- **Estado:** aceptada
- **Evidencia:** fromString(null) y validatePathElement(null) lanzan NullPointerException; `new Address(null, "s")` imprime `null://s`.
- **Alternativas:** (a) aceptarlo como diferencia de lenguaje; (b) tipos `Option<&str>` en la API.
- **Recomendación:** (a); `host = null` sí se representa como None. [Cierre documental 2026-10-31] Clasificación: DIVERGENCIA DE LENGUAJE (null). Bloquea: nada; puede avanzar con (a).
- **Filas afectadas:** AC-PATH-001, 004, 007, 008
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-PATH-5 — Fachada Java ActorPaths

- **Estado:** aceptada
- **Evidencia:** ActorPath.scala:29-65 delega 1:1 en ActorPath; es la pregunta 7 de docs/inventory/actor-classic.md.
- **Alternativas:** (a) excluir; (b) fusionar con AC-PATH-007/008; (c) portar como funciones libres.
- **Recomendación:** (b)/(c): las funciones libres ya cubren el contrato; la exclusión requiere decisión explícita. [Cierre documental 2026-10-31] Clasificación: EXCLUSIÓN DE ALCANCE si se elige (a) (fachada Java); (b)/(c) conservan el contrato. Bloquea: AC-PATH-009 (cierre); puede avanzar: AC-PATH-007/008.
- **Filas afectadas:** AC-PATH-009
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-PATH-6 — Licencia de uri.rs y jstring.rs (comportamiento portado de OpenJDK 21, GPL-2.0 WITH Classpath-exception-2.0)

- **Estado:** aceptada con cambios
- **Evidencia:** crates/rakka-actor/src/actor/uri.rs y jstring.rs reproducen java.net.URI, sun.nio.cs.UTF_8, String.compareTo, Integer.valueOf, Character.digit; el proyecto es Apache-2.0 (docs/upstream.md).
- **Alternativas:** (a) aceptar como reimplementación del comportamiento y declarar la referencia en el encabezado (estado actual); (b) sala limpia desde RFC 2396/3629 y el oráculo; (c) crate externo compatible.
- **Recomendación:** Es una pregunta de licencia, no de semántica; recomendar (b) o (a) con revisión legal. [Cierre documental 2026-10-31] Clasificación: pregunta de LICENCIA (no semántica) que el Owner debe resolver; las fuentes del repositorio no la resuelven. Consecuencias observables: ninguna en comportamiento; el riesgo es legal. Bloquea: publicación de uri.rs/jstring.rs; puede avanzar: el resto de PATH.
- **Filas afectadas:** AC-PATH-002, 004, 005, 006, 007, 011, 014
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (b): reescritura en sala limpia de uri.rs y jstring.rs desde RFC 2396/3986/3629 y los casos grabados, por un agente que no lee los archivos actuales ni código de OpenJDK. No se publica ningún release hasta cerrarla. NOTICE se corrige a 2.0.0. AMPLIACIÓN (Owner, misma fecha): todo código de rakka derivado de fuentes con licencia no compatible con Apache-2.0, o de procedencia dudosa, se reescribe en sala limpia con proceso documentado (ver Q-X-18); el objetivo es eliminar la duda con un proceso, no decidir si algo es legal. (Owner (respuesta al lote 01), 2026-11-18)

### Q-PATH-7 — Address.parse / AddressFromURIString.apply con un octeto IPv4 embebido fuera de rango en un literal IPv6: NumberFormatException de Pekko vs MalformedURLException

- **Estado:** aceptada con cambios
- **Evidencia:** Address.scala:186-188 captura sólo URISyntaxException; medido con el oráculo 2.0.0 (AD-NFE-01 `pekko://sys@[::1.2.3.99999999999]:1`, AD-NFE-02 `pekko://sys@[1:2:3:4:5:6:1.2.3.2147483648]:1`): `java.lang.NumberFormatException: Error at index 9 in: "99999999999"` / `"2147483648"`. `ActorPath::from_string` ya reproduce la NFE (casos nfe-uri-ipv6-*); `Address::parse` (address.rs) la convierte en MalformedUrlError con `uri::parse(s).ok()`. Rust hoy: MalformedURLException.
- **Alternativas:** (a) `Address::parse` devuelve un error propio que distingue NumberFormat de MalformedUrl (cambia la firma pública `Result<Address, MalformedUrlError>`); (b) mantener MalformedUrlError y documentar la diferencia; (c) añadir la variante sólo en un enum de error `#[non_exhaustive]` nuevo.
- **Recomendación:** (a): paridad con Pekko 2.0.0; es una diferencia observable y cambia la API pública, por lo que requiere decisión del Owner. Hasta entonces AD-NFE-01/02 están en `PENDING` del arnés y AC-PATH-004 queda `partial`.
- **Filas afectadas:** AC-PATH-004 ; AC-PATH-005 ; AC-PATH-006
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** «Autorizo modificar la firma pública cuando sea necesario para distinguir los errores de formato numérico, utilizando tipos de error idiomáticos de Rust. Evaluá el impacto sobre consumidores y contratos dependientes, preservando la semántica observable de Pekko.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». Ampliación del alcance (2026-11-29, instrucción en la sesión): «Confirmo que Q-PATH-7 alcanza también a AC-PATH-005, AC-PATH-006 y actor_selection, bajo las siguientes condiciones: Preservar la distinción semántica entre errores de formato numérico y los demás errores de ActorPath. Utilizar tipos de error idiomáticos de Rust. Respetar el comportamiento específico de cada API en Pekko 2.0.0. No propagar automáticamente errores donde Pekko los captura, transforma o resuelve mediante otro comportamiento observable. No introducir cambios de API ajenos a esta decisión. Verificar los consumidores y contratos dependientes mediante TDD y oráculo. Registrar la ampliación de Q-PATH-7 en owner-decisions.tsv.» Ampliación registrada en representación del Owner por su instrucción. (Owner (instrucción en la sesión), 2026-11-29)

### Q-PATH-8 — Superficie pública de ActorPathExtractor

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/Address.scala:222 (objeto público; la fila AC-PATH-006 es `public`); crates/rakka-actor/src/actor/path.rs (`actor_path_extractor` es privada del crate; no hay extractor público) ; docs/evidence/path-numeric-errors.md
- **Alternativas:** (a) publicarla como API pública / (b) aceptar ActorPath::from_string como superficie pública, con la equivalencia demostrada y sus diferencias (devuelve ActorPath, MalformedURLException en lugar de None, descarta elementos vacíos, separa name#uid) / (c) mantener la fila partial
- **Recomendación:** Decidida por el Owner (2026-11-30, owner-decisions.tsv): superficie pública idiomática que preserve el comportamiento del extractor; AC-PATH-006 sólo se cierra con evidencia completa.
- **Filas afectadas:** AC-PATH-006
- **Unidades afectadas:** PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** Superficie pública del extractor. Decisión semántica (2026-11-29): «Autorizo una superficie pública idiomática en Rust que preserve el comportamiento observable del extractor de Pekko. Verificá primero si from_string satisface íntegramente ese contrato. Si lo satisface, reutilizalo y documentá la equivalencia. Si no, implementá mediante TDD la capacidad pública faltante. No agregues APIs redundantes ni cierres AC-PATH-006 sin evidencia suficiente.» Autorización del registro (2026-11-30): «Autorizo registrar Q-PATH-8 conforme a la decisión semántica previamente aprobada. AC-PATH-006 solo puede cerrarse con evidencia completa.» Registrada en representación del Owner por su instrucción. (Owner (instrucción en la sesión), 2026-11-30)

### Q-REF-8 — ActorSelection con un #uid que no es un numero

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala:230-244 ; sonda 2.0.0: NumberFormatException desde tell
- **Alternativas:** (a) no coincide con nadie (conducta actual) / (b) fallar en tell (panic o Result)
- **Recomendación:** (a). Consecuencia: donde Pekko lanza NumberFormatException, el mensaje acaba en dead letters, y el destinatario de ese DeadLetter es un path con `#x` dentro del nombre (`pekko://sys/user/nope#x`), forma que el constructor de ChildActorPath prohíbe (AC-PATH-016). Bloquea el cierre de AC-REF-011.
- **Filas afectadas:** AC-REF-011
- **Unidades afectadas:** REF
- **Origen:** classic-cell
- **Respuesta del Owner:** «Option B approved with these conditions. Q-REF-8 = idiomatic adaptation authorized by the Owner. 1) Add try_tell and try_tell_any returning Result. 2) Evaluate try_forward for API coherence. 3) Keep the existing public signatures. 4) NO panic!, panic_any or unwrap to handle a malformed UID. 5) Publish NO DeadLetter for an invalid UID. 6) Do not deliver the message. 7) Do not confuse a malformed reference with a nonexistent recipient. 8) Use Rakka's existing error types where possible (NumberFormatError exists); do not reproduce the Java exception hierarchy unnecessarily. 9) When `tell` is used instead of `try_tell`, make the error observable through a STRUCTURED tracing event (tracing crate; no subscribers installed, no own logging infrastructure). 10) Document that try_tell is the API that lets the caller recover and handle the error explicitly. Preserve deferred validation: creating an ActorSelection must NOT fail for this reason; the error is detected when sending. Record explicitly that Pekko throws a synchronous exception whereas Rakka uses Result in the fallible API and structured diagnostics in the traditional API; this observable difference is authorized for Q-REF-8 exclusively.» Dependencia autorizada por el Owner: tracing = { version = "0.1", default-features = false }. Opción B, adaptación idiomática autorizada. Se restablece la paridad de Pekko para un #uid no numérico en un ActorSelection: una referencia mal formada se distingue de un destinatario inexistente (que sigue siendo un DeadLetter). No se exige reproducir NumberFormatException como tipo de excepción. Se añaden try_tell, try_tell_any y try_forward, que devuelven Result<(), NumberFormatError> para que quien llama se recupere sin panic; tell, tell_any y forward conservan su firma y, ante el error, no entregan el mensaje, no publican DeadLetter y emiten un evento estructurado de tracing (warn, target rakka_actor::actor::selection) solo en la rama de error. Crear el ActorSelection no falla: el uid se valida al enviar (también cuando el hijo o el padre no existen y en un fallo tras un solo coincidente; tras un fan-out de comodines un fallo es silencioso y no se lee). Diferencia observable autorizada solo para Q-REF-8: Pekko lanza una excepción síncrona desde tell, Rakka devuelve Result en la API falible y diagnóstico estructurado en la tradicional. Se autoriza la dependencia tracing = { version = "0.1", default-features = false } en rakka-actor. Q-REF-7 y Q-REF-9 siguen propuestas. Aclaración del Owner (2026-12-09): `tracing` con la feature `std` queda autorizado exclusivamente como dev-dependency (tests); no se amplían las features de producción. (Owner (instrucción en la sesión), 2026-12-02)

### Q-REF-10 — Mensaje suprimido a una seleccion sin destino: SuppressedDeadLetter

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:683-699 ; sonda 2.0.0: SuppressedDeadLetter
- **Alternativas:** (a) no publicar nada (conducta actual) / (b) portar SuppressedDeadLetter
- **Recomendación:** (a). Consecuencia: un evento que Pekko publica no existe aqui, tambien para PoisonPill y para un mensaje bajo /deadLetters (SuppressedDeadLetter ya existe en los demas caminos). Bloquea el cierre de AC-REF-014, AC-CELL-011 y AC-REF-016.
- **Filas afectadas:** AC-REF-014;AC-CELL-011;AC-REF-016
- **Unidades afectadas:** REF
- **Origen:** classic-cell
- **Respuesta del Owner:** «Apruebo las cuatro recomendaciones.» Opción (b). «Publicar SuppressedDeadLetter cuando corresponda. Reutilizá el tipo existente y preservá las condiciones exactas de publicación de Pekko, evitando eventos duplicados.» Registrada en representación del Owner por su instrucción: «Registrá las cuatro decisiones en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-30)

### Q-REF-11 — ActorSelection con muchos niveles con comodin

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorSelection.scala:208-271 ; deliverSelection recursa por cada coincidencia no final
- **Alternativas:** (a) pila propia: la entrega termina (conducta actual) / (b) fallar al superar una profundidad fija (panic o Result)
- **Recomendación:** (a). Consecuencia: donde Pekko lanza StackOverflowError, el mensaje se entrega. Bloquea el cierre de AC-REF-014.
- **Filas afectadas:** AC-REF-014
- **Unidades afectadas:** REF
- **Origen:** classic-cell
- **Respuesta del Owner:** «Autorizo la adaptación idiomática de Rust que usa una pila explícita para resolver rutas profundas con comodines. No debe reproducirse StackOverflowError ni introducirse recursión que pueda abortar el proceso. Debe preservarse la selección y entrega para rutas válidas; verificá el orden de resolución, las coincidencias, la entrega, el uso de memoria, la complejidad computacional y el comportamiento con rutas profundas. Mantené la prueba de 20.000 niveles y su evidencia; registrá la diferencia observable como adaptación autorizada.» Diferencia autorizada: donde Pekko 2.0.0 lanza StackOverflowError desde tell (deliverSelection recursa por coincidencia no final, ActorSelection.scala:208-271), Rakka recorre con una pila explícita y entrega el mensaje. (Owner (instrucción en la sesión), 2026-12-02)

### Q-REF-12 — deadLetters suscrito al canal DeadLetter de su propio event stream

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:708-715 ; event/EventStream.scala:51-54 ; sonda 2.0.0: StackOverflowError desde tell; las copias a los demás suscriptores dependen del orden de suscripción (2193 si se suscriben antes de deadLetters, 0 si después)
- **Alternativas:** (a) no entregar al deadLetters del mismo stream ningun evento DeadLetter, por cualquier canal (DeadLetter o AllDeadLetters): se filtra por el tipo del evento, no por el canal; los demas reciben cada DeadLetter una vez (conducta actual) / (b) recursar hasta una profundidad fija / (c) rechazar la suscripción
- **Recomendación:** (a). Consecuencia: no hay StackOverflowError ni copias repetidas; recursar en Rust abortaría el proceso. Dos sistemas que se suscriban mutuamente sus deadLetters siguen recursando. Bloquea el cierre de AC-EVT-006.
- **Filas afectadas:** AC-EVT-006
- **Unidades afectadas:** EVT
- **Origen:** classic-cell
- **Respuesta del Owner:** «Autorizo evitar la publicación recursiva de DeadLetters en su propio canal. No debe reproducirse el ciclo infinito ni el desbordamiento de pila; debe preservarse la entrega a los demás suscriptores legítimos; verificá que el filtro no suprima eventos válidos ni altere otras suscripciones; coordiná con AC-EVT-006 (pendiente); registrá la diferencia observable como adaptación autorizada.» Diferencia autorizada: donde Pekko 2.0.0 reenvía el DeadLetter desde deadLetters a sí mismo hasta StackOverflowError (ActorRef.scala:708-715; EventStream.scala:51-54), Rakka no entrega ningún evento DeadLetter al deadLetters del mismo stream y los demás suscriptores reciben una copia. AC-EVT-006 sigue pendiente. (Owner (instrucción en la sesión), 2026-12-02)

### Q-REF-14 — actorOf con nombre null

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala
- **Alternativas:** (a) no aplicable sólo si se demuestran las tres condiciones: el sistema de tipos impide representar el estado, no hay una situación semánticamente equivalente alcanzable en Rust y no se pierde comportamiento observable necesario / (b) representar el estado ausente
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a).
- **Filas afectadas:** AC-REF-009.1
- **Unidades afectadas:** REF
- **Origen:** classic-foundation
- **Respuesta del Owner:** Nombre null (AC-REF-009.1): no aplicable sólo si se demuestran las tres condiciones. «Autorizo clasificar como no aplicables los casos de null en nombres, mensajes y colas únicamente cuando: El sistema de tipos impida representar ese estado. No exista una situación semánticamente equivalente alcanzable en Rust. No se pierda comportamiento observable necesario. [...] Registrá cada decisión individualmente.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-REF-15 — Envío de un mensaje null

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:43-53 ; actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala:657,709
- **Alternativas:** (a) no aplicable sólo si se demuestran las tres condiciones: el sistema de tipos impide representar el estado, no hay una situación semánticamente equivalente alcanzable en Rust y no se pierde comportamiento observable necesario / (b) representar el estado ausente
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a).
- **Filas afectadas:** AC-REF-002
- **Unidades afectadas:** REF
- **Origen:** classic-foundation
- **Respuesta del Owner:** Mensaje null (AC-REF-002): no aplicable sólo si se demuestran las tres condiciones. «Autorizo clasificar como no aplicables los casos de null en nombres, mensajes y colas únicamente cuando: El sistema de tipos impida representar ese estado. No exista una situación semánticamente equivalente alcanzable en Rust. No se pierda comportamiento observable necesario. [...] Registrá cada decisión individualmente.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-RT-4 — Introspeccion de mailbox para SmallestMailbox y Resizer (pressure)

- **Estado:** aceptada
- **Evidencia:** SmallestMailbox.scala:108-153; Resizer.scala:206-226 | Cierre 2026-10-31: Clasificacion: arquitectura (vista interna del mailbox en AC-MBX-019). Evidencia ampliada: SmallestMailbox.scala:96-153 usa is_scheduled/currentMessage/hasMessages/numberOfMessages/isSuspended; Resizer.scala:206-226 (pressure) usa isScheduled, hasMessages, currentMessage, numberOfMessages; OptimalSizeExploringResizer.scala:217-228 usa numberOfMessages + currentMessage != null.
- **Alternativas:** (a) exponer una vista interna de solo lectura del mailbox (is_scheduled, has_messages, number_of_messages, is_suspended, current_message) en AC-MBX; (b) heuristica aproximada
- **Recomendación:** (a) necesaria para paridad; marcar bloqueante si AC-MBX-019 no la ofrece. Consecuencias: sin la vista, SmallestMailbox degrada a heuristica (cambia la eleccion de routee) y los resizers no pueden medir presion/carga. Bloquea la integracion de AC-RT-008, 013.2 y 014 (reportMessageCount); NO bloquea la logica pura de AC-RT-013.1 (capacity/rampup/backoff), de AC-RT-014 (resize/optimize/explore con carga inyectada) ni los constructores. Es el unico Q bloqueante de RT: priorizarlo en AC-MBX.
- **Filas afectadas:** AC-RT-008;AC-RT-013.1;AC-RT-013.2;AC-RT-014
- **Unidades afectadas:** RT
- **Origen:** classic-patterns
- **Respuesta del Owner:** aceptar (a), como vista interna (no API pública estable) en AC-MBX-019. (Owner (respuesta al lote 01), 2026-11-18)

### Q-SCH-1 — Rueda de ticks (LightArrayRevolver) propia vs. timers del runtime

- **Estado:** aceptada
- **Evidencia:** LightArrayRevolverScheduler.scala:50-357; reference.conf:886-927; SchedulerSpec.scala:467-857 (redondeo al tick, ticks-per-wheel, wrap, relojes que dan la vuelta, rechazo de retardos, y un Driver determinista con reloj, waitNanos y startTick sobreescribibles)
- **Alternativas:** (a) portar la rueda (precisión por tick, semántica de redondeo y wrap); (b) tokio::time y emular redondeo a tick
- **Recomendación:** [Clasificación: arquitectura] (a) port de la rueda con `Clock` y `Waiter` inyectables sobre un hilo propio (la rueda es observable: redondeo al tick, ticks-per-wheel, rechazo de retardos); es exactamente el patrón del spec y permite portar 1:1 las pruebas determinísticas. (b) tokio::time con redondeo emulado no es equivalente y no se recomienda. Consecuencias: bloquea la implementación de AC-SCH-008.1/.2/.3, 009, 014, 015; AC-SCH-001..003 pueden probarse antes con el scheduler manual (AC-SCH-010).
- **Filas afectadas:** AC-SCH-001,AC-SCH-002,AC-SCH-003,AC-SCH-008.1,AC-SCH-008.2,AC-SCH-008.3,AC-SCH-009,AC-SCH-014
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a): rueda propia con hilo propio. (Owner (respuesta al lote 01), 2026-11-18)

### Q-SCH-2 — Scheduler pluggable (scheduler.implementation) sin reflexión

- **Estado:** aceptada
- **Evidencia:** reference.conf:906-921; ActorSystem.scala:468,965,1136-1165; ExplicitlyTriggeredScheduler.scala:44-141; ManualTime.scala:34-48
- **Alternativas:** (a) registro por nombre + inyección en builder; (b) sólo inyección
- **Recomendación:** [Clasificación: arquitectura; subordinada a Q-X-2] (a) registro por nombre + inyección en el builder del sistema; el scheduler manual de testkit se registra como `org.apache.pekko.testkit.ExplicitlyTriggeredScheduler`. Consecuencia: el testkit determinista (ManualTime) depende de esto. Bloquea sólo la carga por nombre.
- **Filas afectadas:** AC-SCH-010
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** aceptar (a). (Owner (respuesta al lote 01), 2026-11-18)

### Q-SCH-4 — schedule(...) deprecado: mantener como alias de scheduleAtFixedRate

- **Estado:** rechazada
- **Evidencia:** Scheduler.scala:229-231 (scheduleAtFixedRate delega en schedule), :343-420 (sobrecargas deprecadas desde Akka 2.6.0), :403 (método abstracto); LightArrayRevolverScheduler.scala:134-161; ExplicitlyTriggeredScheduler.scala:52-54; ExplicitlyTriggeredSchedulerSpec.scala:24-106 (ejerce schedule directamente)
- **Alternativas:** (a) alias deprecado; (b) omitir y exponer sólo schedule_at_fixed_rate (propuesta de exclusión, requiere autorización)
- **Recomendación:** [Clasificación: exclusión de alcance (propuesta) o alias] (a): alias deprecado, costo nulo, mismo código interno; (b) exponer sólo `schedule_at_fixed_rate` queda como propuesta de exclusión que requiere autorización. La fila sigue en alcance. No bloquea.
- **Filas afectadas:** AC-SCH-004,AC-SCH-003
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** rechazar (a) (alias deprecado). Elegido (b): sólo schedule_at_fixed_rate, como en 2.0.0. Autoriza la exclusión del alias `schedule` deprecado. (Owner (respuesta al lote 01), 2026-11-18)

### Q-SCH-6 — Rueda del scheduler: `ticks-per-wheel` de 0 o menos

- **Estado:** aceptada
- **Evidencia:** LightArrayRevolverScheduler.scala:57-60,181,271,308-326,341; oráculo Pekko 2.0.0 (SCH-CF-03/04, slices/logs/p12a-pr2-broken-wheel-oracle.txt): con `ticks-per-wheel` 0 o Int.MinValue el scheduler se construye, el ActorSystem arranca, las tareas con retardo 0 corren, las de retardo positivo no corren nunca y el hilo del timer falla con ArrayIndexOutOfBoundsException (:341) y se reinicia sin fin (:308-326)
- **Alternativas:** (a) rechazar `ticks-per-wheel <= 0` al crear el sistema; (b) paridad literal con Pekko (requiere AC-SCH-015 y reproduce el ciclo de fallos y reinicios); (c) paridad con reinicios limitados
- **Recomendación:** ACEPTADA (a) por el Owner 2026-12-02 (instrucción en la sesión). Pekko observado: acepta 0 e Int.MinValue y queda con un scheduler parcialmente inoperante. Rakka: `SchedulerSettings::from_config` rechaza `ticks-per-wheel <= 0` (0, i32::MIN y los demás negativos que pasarían la potencia de dos) con `IllegalArgumentException` `requirement failed: ticks-per-wheel must be greater than 0, but is [<valor>]`, antes de construir la rueda o arrancar el hilo; los demás negativos conservan el mensaje de potencia de dos de Pekko. Sin conversión silenciosa. Justificación: evitar un scheduler inoperante, el ciclo de fallos y reinicios, panics accidentales y detectar el error al configurar. Contratos: AC-SCH-008.1; AC-SCH-015 sigue siendo un contrato independiente. Pruebas: scheduler_settings.rs `a_wheel_without_buckets_is_rejected_before_it_is_built`; tests/classic_scheduler_settings.rs `settings_that_leave_pekko_with_a_broken_scheduler_stop_the_system_from_starting`. Las filas de cases/approved-differences.tsv y las grabaciones del oráculo se añaden en el PR siguiente (3/3). La advertencia del ajuste de `tick-duration` se calcula pero no se registra aún (sin logger): no es parte de esta decisión
- **Filas afectadas:** AC-SCH-008.1
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Opción (a): se rechaza ticks-per-wheel <= 0 durante la validación de la configuración, antes de construir la rueda o iniciar el hilo del temporizador. Divergencia de Pekko 2.0.0 explícitamente autorizada por el Owner (Pekko acepta 0 e Int.MinValue y falla después en el hilo temporizador con ArrayIndexOutOfBoundsException, evidencia del oráculo en slices/logs/p12a-pr2-broken-wheel-oracle.txt). El error nombra la clave y el valor; no hay conversión silenciosa. Las grabaciones originales de Pekko se conservan y se distinguen como diferencia aprobada. (Owner (instrucción en la sesión), 2026-12-02)

### Q-SCH-7 — Scheduler: `shutdown-timeout` negativo

- **Estado:** aceptada
- **Evidencia:** LightArrayRevolverScheduler.scala:81,181; oráculo Pekko 2.0.0 (SCH-CF-05)
- **Alternativas:** (a) rechazar `shutdown-timeout` negativo al leer la configuración; (b) conservarlo como Pekko y fallar en `close()`; (c) recortarlo a cero
- **Recomendación:** ACEPTADA (a) por el Owner 2026-12-02 (instrucción en la sesión). Pekko observado: acepta el valor negativo, el sistema arranca y `close()` falla con `TimeoutException` `Future timed out after [-1000 milliseconds]` (:188-199). Rakka: `SchedulerSettings::from_config` rechaza `shutdown-timeout` negativo con `IllegalArgumentException` `requirement failed: shutdown-timeout must not be negative, but is [<ms>] ms`; no se recorta a cero y el cero y los valores positivos no cambian. Justificación: detectar al configurar un valor que Pekko sólo falla al cerrar. Contratos: AC-SCH-008.1, AC-SCH-014. Pruebas: scheduler_settings.rs `a_negative_shutdown_timeout_is_rejected_not_clamped`; tests/classic_scheduler_settings.rs (mismo caso que Q-SCH-6). Las filas de cases/approved-differences.tsv y las grabaciones del oráculo se añaden en el PR siguiente (3/3)
- **Filas afectadas:** AC-SCH-008.1,AC-SCH-014
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se rechaza un shutdown-timeout negativo durante la validación de la configuración. Adaptación independiente de Q-SCH-6, explícitamente autorizada por el Owner (Pekko lo acepta y close() falla después con TimeoutException 'Future timed out after [-1000 milliseconds]'). El error nombra la clave y el valor; no hay conversión silenciosa. (Owner (instrucción en la sesión), 2026-12-02)

### Q-SCH-8 — Scheduler: carrera entre cancel() y la ejecución de un TaskRunOnClose en close() (S-B0'a)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:188-218,398-430; actor-tests/src/test/scala/org/apache/pekko/actor/SchedulerSpec.scala:661-682 (A2: toda tarea aceptada se ejecuta). Carrera derivada del código fuente, NO reproducida en el oráculo
- **Alternativas:** (a) reclamo atómico: cancelar y ejecutar se excluyen y toda tarea aceptada se ejecuta exactamente una vez; (b) reproducir la secuencia de Pekko tal cual
- **Recomendación:** (a). El Owner aprobó (a) en la sesión del 2026-12-10 como diferencia de implementación autorizada; aceptación registrada por el Owner en docs/decisions/owner-decisions.tsv (2026-12-10). Se implementa en S-B0'a2 (TimerTask::claim_if); S-B0'a1 no la toca
- **Filas afectadas:** AC-SCH-009
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se adopta (a): reclamo atómico; cancelar y ejecutar un TaskRunOnClose en close() se excluyen y toda tarea aceptada se ejecuta exactamente una vez (SchedulerSpec A2). Diferencia de implementación autorizada: la carrera de Pekko se deriva del código fuente (LightArrayRevolverScheduler.scala:188-218,398-430) y no se ha reproducido en el oráculo. Se implementa en S-B0'a2. (Owner (instrucción en la sesión), 2026-12-10)

### Q-SCH-9 — Scheduler: espera acotada de close() (shutdown-timeout) y su ajuste público (S-B0'b)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:89,113,188-199; actor/src/main/resources/reference.conf (pekko.scheduler.shutdown-timeout)
- **Alternativas:** (a) S-B0'b añade el close() acotado por shutdown-timeout y un campo público en system::Settings, sujeto a análisis de compatibilidad; (c) sacar la cláusula C1 de AC-SCH-009 (RECHAZADA por el Owner: no se redistribuyen criterios para mejorar métricas)
- **Recomendación:** (a). El Owner aprobó (a) y rechazó (c) en la sesión del 2026-12-10; aceptación registrada por el Owner en docs/decisions/owner-decisions.tsv (2026-12-10). C1 sigue en AC-SCH-009; AC-SCH-014 sigue pendiente
- **Filas afectadas:** AC-SCH-009,AC-SCH-014
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se adopta (a): S-B0'b añade el close() acotado por scheduler.shutdown-timeout y un campo público en system::Settings, sujeto a análisis de compatibilidad. Se rechaza (c): la cláusula C1 (shutdown-timeout) no sale de AC-SCH-009 para mejorar métricas. S-B0'b termina antes de S-B1. (Owner (instrucción en la sesión), 2026-12-10)

### Q-SCH-10 — Scheduler: clasificación de las excepciones de tareas internas en close() y en el hilo del timer (S-B0'c)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:190-197 (close(): SchedulerException se ignora, InterruptedException y los fatales se propagan y abortan close(), NonFatal se loguea "exception while executing timer task"); actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:403-411 (hilo del timer, executeTask: InterruptedException re-interrumpe el hilo y cuenta como no ejecutada, NonFatal va a ec.reportFailure, un fatal sale de nextTick hacia :307-329). Rakka captura todo pánico en los dos caminos
- **Alternativas:** (a) conservar la clasificación y la propagación observables de Pekko en cada camino, con un mapeo explícito a Throwable y pánicos de Rust; (b) ignorar SchedulerException donde aplique y seguir tras cualquier otro fallo; (c) mantener el catch-all actual como divergencia explícita
- **Recomendación:** (a), recomendada por la revisión independiente de S-B0'a2. El Owner aprobó (a) en la sesión del 2026-12-10; aceptación registrada en docs/decisions/owner-decisions.tsv (2026-12-10). Sin implementar (S-B0'c)
- **Filas afectadas:** AC-SCH-009,AC-SCH-008.3,AC-DSP-001
- **Unidades afectadas:** SCH,DSP
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se adopta (a): «Autorizo como Owner Q-SCH-10 opción (a) y Q-SCH-11 opción (a).» Se conserva la clasificación y propagación observables de Pekko de las excepciones de tareas internas, distinguiendo close() (LightArrayRevolverScheduler.scala:190-197) de la ejecución en el hilo del timer (:403-411), con un mapeo explícito a Throwable y pánicos de Rust. Sin implementar (S-B0'c); no cierra ningún contrato. (Owner (instrucción en la sesión), 2026-12-10)

### Q-SCH-11 — Scheduler: fallo y recuperación del hilo del timer

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:307-329: ante un Throwable loguea "exception on LARS’ timer thread"; si no está parado arranca otro hilo (log.info "starting new LARS thread") sobre la misma rueda; si no puede: log.error "LARS cannot start new thread, ship’s going down!", marca el scheduler parado y clearAll; si ya estaba parado completa stop() con clearAll. Rakka: un pánico termina el hilo sin log ni reinicio, se siguen aceptando tareas y close() convierte el join fallido en una lista vacía, perdiendo en silencio las TaskRunOnClose pendientes. EventStream no tiene canal Info
- **Alternativas:** (a) conservar la recuperación de Pekko: estado de la rueda, logs, reinicio, clearAll con el scheduler parado y fallo del reinicio; (b) no reiniciar: informar el fallo, rechazar tareas nuevas y conservar las TaskRunOnClose pendientes para close(); (c) mantener el comportamiento actual como divergencia explícita
- **Recomendación:** (a), recomendada por la revisión independiente de S-B0'a2. El Owner aprobó (a) en la sesión del 2026-12-10; aceptación registrada en docs/decisions/owner-decisions.tsv (2026-12-10). Depende de Q-SCH-10 (qué fallos matan el hilo). Sin implementar (AC-SCH-015)
- **Filas afectadas:** AC-SCH-015,AC-SCH-009,AC-SCH-008.3,AC-DSP-001
- **Unidades afectadas:** SCH,DSP
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se adopta (a): «Autorizo como Owner Q-SCH-10 opción (a) y Q-SCH-11 opción (a).» Se conserva la recuperación del hilo del timer de Pekko (LightArrayRevolverScheduler.scala:307-329): estado de la rueda, logs, reinicio, clearAll con el scheduler parado y fallo del reinicio. Sin implementar (slice de recuperación, AC-SCH-015); no cierra ningún contrato. (Owner (instrucción en la sesión), 2026-12-10)

### Q-SCH-12 — Scheduler: close() no despierta al hilo del timer; la parada se comprueba tras la espera (S-B0'b1)

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:118-125 (waitNanos: Thread.sleep), 255-265 (stop(): no interrumpe el hilo, espera un tick más), 330-336,364-369 (nextTick: waitNanos va seguido del chequeo de stopped, así que una parada durante la espera termina la espera y para sin ejecutar el bucket por el que esperaba). Rakka d57b96fb: close() hace unpark() y run_timer comprueba closed antes de la espera (scheduler.rs:463-468,558-563). Corrección de la discovery: afirmaba que Pekko ejecuta el bucket pendiente tras completar la última espera; premisa retirada por el Owner el 2026-12-11
- **Alternativas:** (a) paridad con Pekko 2.0.0: sin unpark() en close(), thread::sleep() en el Waiter de producción, chequeo de parada justo tras la espera, clearAll devuelto a close(); sin Condvar ni otra notificación; park/unpark de otros componentes no cambia; (b) mantener unpark() (cierre más rápido, diverge en tiempo y en la carrera del timeout)
- **Recomendación:** (a). El Owner aprobó la versión corregida de (a) en la sesión del 2026-12-11; aceptación registrada en docs/decisions/owner-decisions.tsv (2026-12-11). Ni la conducta de Pekko ni el unpark de Rakka se clasifican como defecto de concurrencia demostrado. Se implementa en S-B0'b1
- **Filas afectadas:** AC-SCH-014,AC-SCH-009
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se adopta la versión corregida de (a): Rakka reproduce Pekko 2.0.0. close() no hace unpark(); el Waiter de producción usa thread::sleep() en lugar de park_timeout(); la parada se comprueba justo después de la espera, así que una parada pedida durante la espera completa esa espera y para sin ejecutar el bucket pendiente, distinto de una parada durante la ejecución de un bucket; las tareas pendientes vuelven por el equivalente de clearAll(); se conservan la ejecución y la cancelación de run-on-close; close() acotado por scheduler.shutdown-timeout con la TimeoutException exacta y la terminación del ActorSystem continúa. Sin park/unpark para el apagado del scheduler de producción (no autoriza quitarlo de otros componentes); sin Condvar ni otra infraestructura de notificación. Se retira la premisa de la discovery anterior (Pekko ejecutaría el bucket pendiente tras la última espera). Ni la conducta de Pekko ni el unpark de Rakka son un defecto de concurrencia demostrado. (Owner (instrucción en la sesión), 2026-12-11)

### Q-SCH-15 — Una tarea pendiente que termina el cierre del scheduler (SCH-RC-02), sin InterruptedException

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/scheduler.rs:106,541; actor/termination.rs:126; cases/oracle-only/scheduler.golden (SCH-RC-01 a SCH-RC-03); upstream/pekko actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:188-210,410, Scheduler.scala:45-47,485-491, ActorSystem.scala:1093,1193-1196,1354, dispatch/AbstractDispatcher.scala:287-305; Q-SCH-10; Q-SYS-9
- **Alternativas:** (a) contener e informar cada fallo, ejecutar todas las tareas y completar la terminación: corrige la conducta de Pekko / (b) la tarea devuelve ControlFlow: Continue sigue; Break(causa) libera el resto sin ejecutarlo, no informa y hace fallar la terminación con esa causa; un panic se informa y se sigue / (c) que un panic pare el cierre
- **Recomendación:** (b). Conserva SCH-RC-02 sin nombrar una interrupción y no enmienda la conducta de Q-SYS-9 ni de Q-SCH-10; el nombre de clase del envoltorio lo escribe el test que compara con el oráculo. (a) es una divergencia en todas las observaciones de SCH-RC-02. Hoy ninguna aplicación de Rakka puede observar la diferencia: la tarea es interna. Necesita una excepción acotada al criterio 10 del plan, porque la variante no tiene productor hasta S-B1.
- **Filas afectadas:** AC-SCH-009 ; AC-SYS-005
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (b): la tarea pendiente devuelve ControlFlow y se conserva SCH-RC-02. Se autoriza la excepción acotada al criterio 10 del plan para CloseError::Stopped hasta S-B1; si al terminar S-B1 ninguna tarea devuelve Break, la pregunta vuelve al Owner. (Owner (instrucción en la sesión), 2026-12-18)

### Q-SCH-16 — Lista de clases fatales de la JVM en el cierre del scheduler

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/scheduler.rs:541,594-600; actor/scheduler_tests.rs:1409; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:190-197; Q-SCH-10; Q-SUP-6
- **Alternativas:** (a) eliminar la lista y su test / (b) conservarla como Break
- **Recomendación:** (a). No tiene productor ni grabación, y un abort, un desbordamiento de pila o la memoria agotada terminan el proceso antes de llegar a close(). No cambia el cierre: todo fallo que Rust puede producir ya sigue la rama ordinaria. Enmienda sólo la parte de Q-SCH-10 que pide un mapeo a Throwable. No responde Q-SYS-2 ni Q-SYS-10.
- **Filas afectadas:** AC-SCH-009
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a): se elimina la lista de clases fatales de la JVM en el cierre del scheduler, no aplicable a Rust. Enmienda sólo la parte de Q-SCH-10 que pide un mapeo a Throwable; no responde Q-SYS-2 ni Q-SYS-10. (Owner (instrucción en la sesión), 2026-12-18)

### Q-SCH-17 — SchedulerException de una tarea interna durante close()

- **Estado:** aceptada
- **Evidencia:** upstream/pekko actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala:190-197; crates/rakka-actor/src/actor/scheduler.rs:545; crates/rakka-actor/src/actor/scheduler_tests.rs:1328,1357,1594; Q-SCH-15
- **Alternativas:** (a) la regla desaparece: una tarea que no quiere ser informada devuelve ControlFlow::Continue / (b) un tercer resultado de la tarea, «ignorado»
- **Recomendación:** (a). Ningún código de producción lanza esa excepción y Continue ya significa que no hay nada que informar. La línea SCH-RC-01 se compara con una tarea que devuelve Continue.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (instrucción en la sesión), 2026-12-18)

### Q-SCH-18 — Comparación de SCH-TR-09 (cola interrumpida al recibir el fallo del hilo del temporizador)

- **Estado:** aceptada
- **Evidencia:** cases/oracle-only/scheduler.golden SCH-TR-09 y SCH-TR-08; crates/rakka-actor/src/actor/scheduler_tests.rs (comparación de SCH-TR-09 en 8f1d858e); Q-X-65; docs/evidence/slices/str-003-oracle-audit.md
- **Alternativas:** (a) sin contraparte nativa, como las dos grabaciones de creación de Q-X-65: el id queda en cases/oracle-ids/scheduler.txt y en el golden, y el test nombra la omisión / (b) una comparación nativa con un panic, que espera la línea de SCH-TR-08 y se llama SCH-TR-09 / (c) más adelante, con una interrupción nativa
- **Recomendación:** (a). Nada se interrumpe en Rust (Q-X-65) y lo que SCH-TR-09 comprueba, que el traspaso no cambia cuando una cola falla al recibir el fallo, ya lo compara SCH-TR-08; la frase del evento también difiere (interrupted during message send frente a swallowing exception during message send). (b) compararía con una línea que no es la grabada para ese caso.
- **Filas afectadas:** ninguna fila cambia de estado
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (script de registro externo), 2026-12-18)

### Q-SCH-19 — Clase, causa e identidad de lo que lanza una tarea del oráculo, en los goldens de SCH-TR, SCH-RC-03, MBX-RS-01, MBX-SU y callbacks-failing

- **Estado:** aceptada
- **Evidencia:** ADR-0002 (Classification: un panic se trata como RuntimeException); cases/oracle-only/scheduler.golden SCH-TR-* y SCH-RC-03; docs/evidence/slices/str-003-oracle-audit.md
- **Alternativas:** (a) se aceptan como representación: una tarea sólo puede entrar en pánico, así que la clase es RuntimeException, no hay cadena de causas (causeOfCause=none) ni identidad (sameInstance=false), y el test escribe esos nombres / (b) se amplía el contrato de un panic con causa e identidad, lo que reabre ADR-0002 / (c) esas comparaciones pasan a no aplicables
- **Recomendación:** (a). La conducta del runtime es la misma y la línea sigue comparándose con el golden tras el reemplazo. (b) contradice que un panic conserva su texto y nada más. (c) pierde once comparaciones que pasan. Con el reemplazo, dos campos comparados (causeOfCause y sameInstance) pasan a ser constantes en ambos lados.
- **Filas afectadas:** ninguna fila cambia de estado
- **Unidades afectadas:** SCH
- **Origen:** classic-dispatch
- **Respuesta del Owner:** Se aprueba (a), la recomendada. Los campos normalizados causeOfCause (none) y sameInstance (false) dejan de ser aserciones de paridad independientes: son constantes en ambos lados tras el reemplazo y el test escribe esos nombres. RuntimeException queda como representación sólo del oráculo; el runtime nativo no la expone. (Owner (script de registro externo), 2026-12-19)

### Q-SER-1 — Resolución de bindings y manifests sin jerarquía de clases JVM

- **Estado:** aceptada
- **Evidencia:** Serialization.scala:326-390,507-520 (isAssignableFrom, orden subtipo-primero); SerializeSpec.scala:191-243 (8 casos de jerarquía/interfaz); reference.conf:817-831 (claves FQCN JVM como "[B", "java.io.Serializable", "scala.Long"); Serialization.scala:241-258 (manifest = nombre de clase cargado por reflexión)
- **Alternativas:** (a) Registro de tipos con relación de supertipos declarada (marker traits registrados) y orden por especificidad; (b) solo coincidencia exacta de TypeId (sin jerarquía) y bindings por enum cerrado; (c) bindings por nombre lógico de mensaje (string estable) en lugar de FQCN
- **Recomendación:** (a) con (c) para manifests: cada tipo registrado declara su nombre lógico y supertipos; las claves FQCN de reference.conf se aceptan como alias de nombre lógico; reutilizar la solución de Q-X-6 (jerarquía en EventStream). Conserva el desempate y el aviso "Multiple serializers found". El typo "synch" de un mensaje (Serialization.scala:277) queda a elección: copiar o corregir | Clasificación (cierre documental 2026-10-31): arquitectura (representación de tipos y jerarquías JVM).
- **Filas afectadas:** AC-SER-001.1; AC-SER-001.2; AC-SER-001.3; AC-SER-002; AC-SER-003.2; AC-SER-003.3; AC-SER-003.5
- **Unidades afectadas:** SER
- **Origen:** classic-io-ser
- **Respuesta del Owner:** aceptar (a)+(c), incluido el comportamiento de 2.0.0 con includeManifest=false. El typo "synch" se copia por compatibilidad de configuración. (Owner (respuesta al lote 01), 2026-11-18)

### Q-SUP-1 — Modelo de errores para deciders: jerarquía Exception/Error/Throwable y tipos de fallos del ciclo de vida

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:210-223,246-301 ; actor/src/main/scala/org/apache/pekko/actor/Actor.scala:166-295 ; actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:372 (decider.applyOrElse(cause, escalateDefault)) ; actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:216-245
- **Alternativas:** (a) enum Failure { Init, Killed, DeathPact, PreRestart, PostRestart, User(Box<dyn Error>), Panic } con downcast para makeDecider / (b) Box<dyn Error> con downcast_ref / (c) códigos
- **Recomendación:** (a); Q-X-5 decide si Panic se mapea a Escalate (equivalente de Error/Throwable) o a Restart; el decider por defecto debe reproducir Stop para Init/Killed/DeathPact, Restart para User y Escalate para Panic si se acepta [2026-10-31 cierre documental] Clasificación: arquitectura y divergencia funcional (Error/Throwable vs panic). Es la decisión con más filas dependientes: define el tipo de causa que ven todos los deciders, `Failed`, logFailure y las excepciones del ciclo de vida. Consecuencia observable: en Pekko un Throwable que no es Exception ESCALA con el decider por defecto; si en Rust un `panic` se mapea a Escalate hay que garantizar que el supervisor raíz lo detenga; si se mapea a Restart se pierde esa propiedad. Bloquea: `impl` de AC-SUP-004/012/017 y, indirectamente, AC-SUP-001/003/008/013/018/021 y AC-CELL-002.2/007.4. Puede avanzar: la planificación de ciclo de vida sin deciders, AC-SUP-006.x (aritmética) y DW. Decidir junto con Q-X-5.
- **Filas afectadas:** AC-SUP-004 ; AC-SUP-012 ; AC-SUP-017 ; AC-SUP-021
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED, alternativa (d), con condiciones. Mantener Throwable e incorporar clasificación y jerarquía suficiente para reproducir los deciders de Pekko. Exception como categoría predeterminada documentada para errores de usuario. Permitir declarar explícitamente categorías y jerarquías. ActorInitializationException, ActorKilledException y DeathPactException deben producir Stop, incluyendo sus subtipos cuando corresponda. Las demás Exception producen Restart. Los Throwable que no sean Exception producen Escalate. Los panic de Rust se rigen por Q-X-5. No construir una emulación general del sistema de excepciones de Java. No utilizar comparaciones de nombres exactos como sustituto de la semántica de subtipos. Verificar mediante TDD y oráculo las clases conocidas, desconocidas, derivadas y los deciders personalizados. No autoriza otras decisiones, exclusiones ni desviaciones. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-SUP-2 — Aritmética de la ventana de reinicios (withinTimeRange.toMillis.toInt y System.nanoTime)

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:58-90,303-309,550 ; actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:58-88,549-550,660-662 ; actor-tests/src/test/scala/org/apache/pekko/actor/RestartStrategySpec.scala:43-277 ; actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorSpec.scala:572-612 ; [2026-11-30 ficha actualizada] FaultHandling.scala:550,663 (2.0.0): la ventana se satura con math.min(Int.MaxValue, toMillis); el texto sobre un cast que envuelve estaba desactualizado
- **Alternativas:** (a) usar u64 de milisegundos con Instant monótono, saturando en lugar de truncar a Int / (b) replicar el truncamiento a i32 / (c) Duration nativa
- **Recomendación:** (a): diferencia observable sólo para ventanas mayores a ~24.8 días (Int overflow); la ventana empieza en la primera solicitud, no se desliza, y la comparación es "<= window" [2026-10-31 cierre documental] Clasificación: representación con una divergencia funcional menor. Incertidumbre resuelta midiendo/leyendo: `withinTimeRange.toMillis.toInt` es un cast que ENVUELVE (no satura): 25 días = 2_160_000_000 ms → Int −2_134_967_296; con ventana negativa `(now − windowStart) <= toNanos(window)` es falso, así que la ventana nunca contiene el fallo (cuenta = 1 y reinicio siempre permitido: equivale a "sin límite"). Para ventanas ≤ 24,8 días el comportamiento es el normal. Opciones: (a) saturar a u64 (diferencia solo para > 24,8 días: la ventana funcionaría como ventana real), (b) replicar el cast i32 (paridad exacta, incluido el comportamiento anómalo). Bloquea: `impl` de AC-SUP-006.2 (borde de ventana enorme). Puede avanzar: AC-SUP-006.1 y todo lo demás (la aritmética normal es idéntica).
- **Filas afectadas:** AC-SUP-006.1 ; AC-SUP-006.2 ; AC-SUP-021
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** «Apruebo las cuatro recomendaciones.» Opción (a). «Saturar el valor conforme al comportamiento de Pekko 2.0.0. Actualizá la ficha desactualizada y verificá mediante TDD y oráculo los límites, desbordamientos y comportamiento de withinTimeRange.» Registrada en representación del Owner por su instrucción: «Registrá las cuatro decisiones en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-30)

### Q-SUP-3 — Causa de una excepción en Throwable: logFailure publica el mensaje de la causa de ActorInitializationException

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:406-414 ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:673-705 ; sonda del oráculo 2.0.0: preStart que lanza publica Error con mensaje "init"
- **Alternativas:** (a) campo `cause: Option<Box<Throwable>>` en Throwable (rompe la construcción por literal) / (b) canal interno junto a Failed, sin cambiar la API (hay que arrastrarlo al escalar) / (c) aceptar la divergencia: se publica el mensaje de la propia excepción
- **Recomendación:** (a). Hasta decidir se publica el mensaje propio ("<path>: exception during creation, ..." o "exception post restart ...") en vez del de la causa
- **Filas afectadas:** AC-SUP-018
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** aceptar (a): Throwable lleva un campo `cause: Option<Box<Throwable>>`; se acepta que rompe la construcción por literal. logFailure publica el mensaje de la causa de ActorInitializationException como Pekko. Evidencia: FaultHandling.scala:406-414, ActorCell.scala:673-705 y sonda del oráculo 2.0.0 (un preStart que lanza publica Error con mensaje "init"). Pendiente de implementación. Registrada en representación del Owner por su instrucción expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-SUP-6 — Errores fatales (los que NonFatal no recoge): Pekko no los supervisa

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:353-359 (handleNonFatalOrInterruptedException) ; actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:579
- **Alternativas:** (a) supervisar cualquier Throwable lanzado (uno declarado como Error escala) / (b) dar un trato propio a los declarados como VirtualMachineError, ThreadDeath, LinkageError o ControlThrowable
- **Recomendación:** Decidida por el Owner (2026-11-28; owner-decisions.tsv): (a) con cambios. Se supervisan los fallos recuperables que puedan representarse y capturarse en Rust, con la clasificación Exception/Error de Q-SUP-1 y las políticas Q-X-5 y Q-X-21; no se promete recuperación ante panic=abort, abortos del proceso, corrupción de invariantes ni otros fallos irrecuperables. Divergencia registrada: Pekko no supervisa los errores fatales de la JVM (los que NonFatal no recoge); Rakka supervisa también un Throwable declarado con una de esas clases (VirtualMachineError, ThreadDeath, LinkageError, ControlThrowable), que escala por la jerarquía de actores. Q-MBX-17 sigue proposed
- **Filas afectadas:** AC-SUP-001 ; AC-SUP-004
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED WITH CHANGES, alternativa (a). Supervisar los fallos recuperables que puedan representarse y capturarse en Rust. Preservar la clasificación Exception/Error de Q-SUP-1 y las políticas Q-X-5 y Q-X-21. No prometer recuperación ante panic=abort, abortos del proceso, corrupción de invariantes u otros fallos irrecuperables. Registrar explícitamente la divergencia respecto de los errores fatales específicos de la JVM. Q-MBX-17 permanece PROPOSED hasta demostrar que continuar la ejecución después de un panic durante un turno preserva las invariantes del runtime. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-SUP-7 — Forma pública de la clasificación de Throwable: campo privado superclasses, with_superclasses e is_a

- **Estado:** aceptada con cambios
- **Evidencia:** crates/rakka-actor/src/actor/fault.rs ; crates/rakka-actor/tests/classic_long_cause_chains.rs (texto de Debug)
- **Alternativas:** (a) campo privado `superclasses`, que sólo se fija con `with_superclasses(iterable)` (la más cercana primero) y sólo se consulta con `is_a(nombre)`, sin lectura directa / (b) campo público / (c) un tipo público descriptor de clase en lugar de nombres
- **Recomendación:** Aceptada con condiciones e implementada: class, message, cause y superclasses cerrados fuera del crate, con constructores new, illegal_state, with_cause y with_superclasses y accesores class(), message(), cause() y superclasses() (la lista declarada). Rompe la API: fuera del crate no se construye un Throwable por literal ni se desestructura; Debug imprime `superclasses` y PartialEq lo compara (declarar o no la misma jerarquía da valores distintos). No hay release publicado
- **Filas afectadas:** AC-SUP-004
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED con condiciones: encapsular los campos de Throwable e impedir su construcción directa desde fuera del crate. Proporcionar constructores públicos idiomáticos. Preservar acceso de lectura a la información relevante. Permitir errores personalizados y sus jerarquías. Garantizar las invariantes de clasificación establecidas en Q-SUP-1. Preservar las cadenas de causas. Incorporar tests de la API pública desde fuera del crate. Documentar el cambio incompatible de API. Evitar restricciones adicionales que no estén justificadas por los contratos. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-SUP-8 — Si with_superclasses puede cambiar la jerarquía de una clase que el runtime conoce

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/fault.rs known_superclass, is_a ; crates/rakka-actor/tests/classic_throwable_known_classes.rs ; condición de Q-SUP-7 de garantizar las invariantes de Q-SUP-1
- **Alternativas:** (a) una clase que el runtime conoce conserva su propia jerarquía y lo declarado sobre ella se ignora / (b) lo declarado gana siempre / (c) la declaración sólo puede añadir superclases a las conocidas
- **Recomendación:** El Owner eligió (a) en la sesión (2026-11-27); registro en owner-decisions.tsv pendiente de su autorización. Implementada: desde la primera clase conocida de la cadena (la propia o una declarada) valen sólo las superclases del runtime; lo declarado se conserva en el valor
- **Filas afectadas:** AC-SUP-004
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** Q-SUP-8: a Registrada en representación del Owner por su autorización expresa (2026-11-28). (Owner (instrucción en la sesión), 2026-11-27)

### Q-SUP-9 — Frase de AC-SUP-010 «un actor fallado no se suspende de nuevo por cascada propia» frente a handleInvokeFailure, que suspende siempre

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:57-58,214-225 ; actor/src/main/scala/org/apache/pekko/dispatch/Mailbox.scala:148-155 ; crates/rakka-actor/src/actor/refailure_tests.rs
- **Alternativas:** (a) corregir la frase del contrato según el código: handleInvokeFailure llama siempre suspendNonRecursive (:218), sin guarda isFailed, y cada fallo incrementa suspendCount; isFailed sólo decide el perpetrador y qué hijo se salta (:220-225) / (b) mantener la frase, que repite el comentario de :57-58, y cambiar la conducta de Rakka para no suspender de nuevo, apartándose del código de Pekko
- **Recomendación:** Decidida por el Owner (2026-11-28; owner-decisions.tsv): (a). La frase del contrato se corrigió según el código; la conducta de Rakka (AC-SUP-001) no cambia y los criterios de aceptación no se reducen
- **Filas afectadas:** AC-SUP-010
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** ACCEPTED, alternativa (a). Corregir la descripción del contrato SUP-010 para que represente fielmente el comportamiento de Pekko. No modificar Rakka únicamente para satisfacer una descripción incorrecta. No reducir los criterios funcionales de aceptación. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-SUP-11 — Forma pública de los puntos de extensión de SupervisorStrategy: decider (con sender()), handleChildTerminated, processFailure, handleFailure, logFailure y loggingEnabled sobrescribibles; resumeChild y restartChild finales, invocables

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:322-451,394,552-567,665-678 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:305-351 ; actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorMiscSpec.scala:143-179 ; actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:215-245 ; crates/rakka-actor/src/actor/supervision.rs ; crates/rakka-actor/src/actor/props.rs
- **Alternativas:** (a) métodos con valor por defecto en el trait `Actor` (`decide`, `handle_child_terminated`, `handle_failure`, .., con `&mut self` y `ActorContext`): sólo añade, pero los puntos de extensión pasan del objeto estrategia al actor / (b) builders en `OneForOneStrategy` y `AllForOneStrategy` que reciben cierres con `&mut ActorContext`: siguen en la estrategia, pero los campos nuevos rompen construir esos structs por literal y destructurarlos, hoy con todos sus campos públicos / (c) `SupervisorStrategy` pasa de enum a trait con métodos por defecto (lo que anota la columna de diseño del inventario): rompe los `match`, `.into()` y el tipo que devuelve `supervisor_strategy` / (d) variante nueva `SupervisorStrategy::Custom(Arc<dyn ..>)` sobre un trait cuyos métodos por defecto son la conducta de Pekko, con funciones públicas para llamar a esa conducta (el `super` de Scala): conserva las construcciones actuales y rompe un `match` exhaustivo ajeno; además `max_nr_of_retries()`, `decide()` e `is_all_for_one()`, públicos en el enum, quedan sin respuesta definida para `Custom`
- **Recomendación:** (d), sin implementar: cubre los seis puntos sobrescribibles (decider, handleChildTerminated, processFailure, handleFailure, logFailure, loggingEnabled) con una sola forma, igual que una subclase de Pekko, sin cambiar cómo se construyen hoy las estrategias; queda por definir qué responden `max_nr_of_retries()`, `decide()` e `is_all_for_one()` para `Custom`. En (b), (c) y (d) los métodos no pueden mutar los campos del actor (una clase anónima de Scala sí); lo comparten por `Arc`. Además de la forma, `processFailure` y `handleFailure` exigen un `ChildRestartStats` público (hoy `RestartStats` es interno). Mientras no se responda quedan bloqueados AC-SUP-013 y la condición de hijos nuevos durante la espera de AC-CELL-007.2
- **Filas afectadas:** AC-SUP-013 ; AC-CELL-007.2
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** «Apruebo las cuatro recomendaciones.» Opción (d). «Autorizo SupervisorStrategy::Custom. Debe cubrir los seis puntos de extensión de Pekko mediante una API idiomática de Rust, preservando: Las estrategias existentes y su comportamiento. Las garantías de concurrencia. La seguridad de tipos y ownership. La propagación de causas y fallos. La capacidad de personalización observable de Pekko. Evitá reproducir literalmente la jerarquía de clases de Scala.» Registrada en representación del Owner por su instrucción: «Registrá las cuatro decisiones en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-30)

### Q-SUP-12 — Prueba de estrés reducida de AC-SUP-010 como evidencia

- **Estado:** aceptada
- **Evidencia:** actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorHierarchySpec.scala:139-349,426-660,916-941 ; crates/rakka-actor/src/actor/supervision_stress_tests.rs ; crates/rakka-actor/src/actor/supervision_stress_tests/driver.rs
- **Alternativas:** (a) aceptarla como evidencia funcional complementaria, no como porte 1:1 / (b) aceptarla como porte 1:1 / (c) no aceptarla como evidencia
- **Recomendación:** Decidida por el Owner (2026-11-28; owner-decisions.tsv): (a). Conserva: 500 actores con amplitud 6; los parámetros aleatorios de Failure y sus proporciones; ningún mensaje procesado estando fallado o suspendido (suspendCount 0); ninguna instancia recibe dos veces preRestart; los hijos tras un reinicio; Ready únicos; todos los pong; al parar, ningún actor sin reanudar ni vivo; ninguna excepción sin manejar; añade que las 3 corridas recorren las 9 ramas de fallo y que el sistema termina. No conserva: dispatcher propio (nombre de hilo, log de suspend/resume), volcados de log y Dump/Abort, plazos de fase de 5 s (un plazo de 90 s por semilla), stressTestStopped, longitud (Pekko: 500000 acciones y semilla aleatoria; aquí 5000 por cada una de 3 semillas fijas, que no fijan el intercalado). Es una caracterización (pasó al escribirse, sin RED) y no un caso grabado. AC-SUP-010 sigue partial: el porte 1:1 del estrés no está demostrado
- **Filas afectadas:** AC-SUP-010
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** Acepto la prueba reducida como evidencia funcional complementaria, no como porte 1:1 del estrés original. Documentar qué condiciones, aserciones y garantías conserva y cuáles no. Mantener pendiente cualquier criterio que todavía no esté demostrado. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-SUP-13 — Parada de emergencia (AC-SUP-016): si es una dependencia necesaria de AC-CELL-021 y si se implementa

- **Estado:** aceptada
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:214-245 ; actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-147,226-228 ; crates/rakka-actor/src/actor/cell.rs `fail` ; docs/evidence/slices/EmergencyStopProbe.java
- **Alternativas:** (a) es dependencia necesaria: implementar AC-SUP-016 antes de cerrar AC-CELL-021 / (b) no es dependencia (ninguna cláusula de la fila hace fallar el manejo): AC-CELL-021 se cierra y AC-SUP-016 queda aparte / (c) no portar la parada de emergencia, por accidental, con exclusión explícita
- **Recomendación:** Decidida por el Owner el 2026-11-28 (owner-decisions.tsv): AC-SUP-016 se implementa y no es una dependencia semántica necesaria de AC-CELL-021, demostrado por la matriz y la revisión independiente. AC-CELL-021 `done`; AC-SUP-016 sigue `partial`.
- **Filas afectadas:** AC-CELL-021 ; AC-SUP-016
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** AC-SUP-016 (parada de emergencia) se implementa; y no es una dependencia semántica necesaria de AC-CELL-021, a condición de que la matriz de trazabilidad y la revisión independiente lo demuestren. Texto de la instrucción: «Se implementa AC-SUP-016. Acepto que AC-SUP-016 no es una dependencia semántica necesaria de AC-CELL-021, siempre que la matriz de trazabilidad y la revisión independiente lo demuestren. Registrá ambas decisiones por su descripción semántica, no por las letras de las alternativas. Cerrá AC-CELL-021 cuando todas sus cláusulas aplicables estén verificadas. No cierres AC-SUP-016 mientras tenga comportamientos pendientes de verificar.» Registrada en representación del Owner por autorización de la instrucción. (Owner (instrucción en la sesión), 2026-11-28)

### Q-SUP-15 — Un Resume que no se puede enviar a un hijo deja suspendidos para siempre a ese hijo y a los siguientes

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:130-153,214-245 ; crates/rakka-actor/src/actor/cell.rs `fault_resume` ; casos fp-resume-send-fails (Pekko 2.0.0 y Rakka)
- **Alternativas:** (a) mantener la conducta de Pekko / (b) divergir: avisar a cada hijo por separado en resumeChildren (como finishRecreate), informando lo que lance / (c) divergir: no volver a suspender en el manejo del fallo a los hijos que no recibieron el Resume
- **Recomendación:** (a), implementada: es la conducta de Pekko 2.0.0. El Owner pidió verificar que ningún actor quede suspendido indefinidamente por fallos de propagación; éste es el camino reproducido y grabado en que ocurre y sólo se conoce un disparador patológico. No se afirma que sea el único: leído en el código, sin confirmar (sin test ni caso), podrían dejarlo suspendido un padre que reinicia o termina y espera a un hijo cuando lanza el envío de terminate() a un hijo muerto aún listado o el unwatch a un vigilado muerto (cell.rs `terminate`; FaultHandling.scala:180-212 se lee igual), y un lanzamiento dentro de watched_actor_terminated antes de handle_child_terminated. Mientras no se responda AC-SUP-001 sigue partial
- **Filas afectadas:** AC-SUP-001
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** «Acepto conservar inicialmente la paridad con Pekko. Registrá el comportamiento, reproducilo mediante una prueba determinista y documentá el riesgo de suspensión permanente. No lo consideres un comportamiento deseable ni una exclusión general. Cualquier mejora deliberada respecto de Pekko deberá evaluarse por separado.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-SUP-20 — Escalado por defecto sin la jerarquía Error/Exception: qué sustituye a Severe

- **Estado:** aceptada
- **Evidencia:** upstream/pekko actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:216-223,238-243,308,371, dungeon/FaultHandling.scala:113,159-160, ActorRefProvider.scala:517-534; docs/src/main/paradox/fault-tolerance.md:86,95; actor-typed internal/adapter/ActorAdapter.scala:55-58; crates/rakka-actor/src/actor/cell.rs:1407,1478; nueve grabaciones cl-* y gs-*; Q-SUP-1; Q-X-59; Q-X-60
- **Alternativas:** (a) una variante que sólo construye el runtime; el usuario necesita un decider propio / (b) Failure::unrecoverable(e) y FailureKind::Unrecoverable: quien falla declara que las estrategias por defecto no lo cubren / (c) la estrategia lista los tipos que escalan / (d) sin variante: la invariante rota es un panic
- **Recomendación:** (b). Conserva las nueve grabaciones, incluidas las tres en que el sistema termina a través de /user, que (a) y (c) cambian sin que ningún decider de la aplicación pueda evitarlo. No hay jerarquía, nombres ni texto, y `?` nunca la produce. La producen el runtime, por sus dos invariantes, y el usuario; la leen las dos estrategias integradas y el adaptador de Typed. Enmienda en Q-X-59 el nombre y la definición de Severe; la cláusula de Q-SUP-1 sigue en vigor. Q-X-60 no cambia.
- **Filas afectadas:** AC-SUP-001 ; AC-SUP-004 ; AC-SUP-005
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** Se aprueba (b): Failure::unrecoverable y FailureKind::Unrecoverable sustituyen a Severe de Q-X-59; las estrategias por defecto escalan ese fallo, `?` nunca lo produce y un panic sigue reiniciando (Q-X-60). (Owner (instrucción en la sesión), 2026-12-18)

### Q-SUP-21 — Throwables.isFatal, isNonFatal y sneakyThrow sin Throwable

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/fault.rs:383-391; crates/rakka-actor/tests/japi_throwables.rs (78 veredictos grabados); upstream/pekko actor/src/main/scala/org/apache/pekko/japi/Throwables.scala:20-63; Q-SUP-19; Q-X-21
- **Alternativas:** (a) declarar la fila no aplicable al modelo nativo y eliminar las tres con Throwable, conservando las grabaciones / (b) trasladarlas a la vista de compatibilidad
- **Recomendación:** (a), aceptada por el Owner. Clasifican clases de la JVM y ningún código del runtime las usa. Cambio de aplicabilidad autorizado: AC-JAPI-005.3 pasa a no aplicable al modelo nativo, sigue en el denominador con este motivo y conserva sus 78 veredictos grabados; su fila del inventario cambia en el slice que las elimina.
- **Filas afectadas:** AC-JAPI-005.3
- **Unidades afectadas:** JAPI
- **Origen:** classic-cell
- **Respuesta del Owner:** Se aprueba (a). «ACCEPT option (a). JVM-specific isFatal, isNonFatal and sneakyThrow have no place in the native Rust API. Record the affected contract and authorized applicability change.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-SUP-22 — Errores del usuario que en Pekko extienden ActorInitializationException, ActorKilledException o DeathPactException

- **Estado:** aceptada
- **Evidencia:** upstream/pekko actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:213-219; crates/rakka-actor/src/actor/supervision.rs (default_decider); rust/app-cases/cl-init-subtype-stops, cl-init-subtype-cause; ADR-0002 (Classification)
- **Alternativas:** (a) un error del usuario es siempre Recoverable y el decider por defecto lo reinicia: quien quiera otra cosa escribe su decider, y las dos grabaciones se reproducen con el decider del escenario / (b) un constructor público Failure::stopping(e), con una directiva por defecto Stop / (c) las dos grabaciones pasan a no aplicables
- **Recomendación:** (a). En Rust un error no extiende FailureKind y ADR-0002 ya dice que se decide por tipo o por clase de fallo. Es una divergencia observable del decider por defecto, sólo para subclases declaradas por el usuario. (b) añade API que nadie pidió; (c) pierde dos comparaciones que hoy pasan.
- **Filas afectadas:** AC-SUP-001
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (instrucción en la sesión), 2026-12-18)

### Q-SUP-23 — RuntimeError::CellNotMade(Failure) fuera de la lista del criterio 4

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/failure.rs:217; crates/rakka-actor/src/actor/cell.rs:338; docs/en/architecture/failure-migration.md (criterio 4); revisión C4
- **Alternativas:** (a) aceptar que un error del runtime lleve el Failure que impidió hacer la celda de un hijo, como causa de un fallo de inicialización, y ampliar la redacción del criterio 4 con esa excepción / (b) guardar la causa como Arc<dyn Error + Send + Sync> y no como Failure / (c) quitar la causa y dejar sólo su texto
- **Recomendación:** (a). Es la causa de un fallo de inicialización, un dato de lo que el runtime estaba haciendo (ADR-0002, eventos con la causa como dato) y conserva la cadena de causas que el replay imprime. (b) cumple el criterio 4 tal como está escrito, sin excepción, a costa de una conversión y de perder la identidad (is_same) de esa causa; (c) pierde la cadena de causas.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** SUP
- **Origen:** classic-cell
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (script de registro externo), 2026-12-18)

### Q-SYS-7 — Forma pública de crear un ActorSystem desde una Config y de exponer sus Settings

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:301 (`apply(name, config)`), :846-860 (nombre, amendSlf4jConfig, `new Settings`), :387-491 ; crates/rakka-actor/src/actor/system_from_config.rs ; tests/classic_system_from_config.rs
- **Alternativas:** (a) `ActorSystem::create_from_config(name, Config) -> Result<ActorSystem, CreateError>`, `ActorSystem::config_settings() -> Option<&config::Settings>` y `CreateError` (`Actor`, `Settings`, `Deployer`); `create` y `create_with_settings` no leen ninguna Config; (b) todo sistema tiene Config: `create(name)` carga la de la aplicación como `ConfigFactory.load` y `settings()` devuelve `config::Settings` con los ajustes del runtime dentro; (c) builder `ActorSystem::builder(name).config(..).build()` (equivalente propuesto en AC-SYS-001.2)
- **Recomendación:** [Clasificación: arquitectura (API pública)] (a), implementada provisionalmente; (b) cuando se porte AC-SYS-001.2. La clase y el mensaje de cada rechazo son los de Pekko en las tres. Consecuencias observables: con (a) `config_settings()` es `None` en un sistema creado sin Config y `create(name)` no lee `application.conf`, a diferencia de `ActorSystem(name)`. Bloquea: el cierre de las filas listadas; puede avanzar: todo el comportamiento. Reversible antes del primer release.
- **Filas afectadas:** AC-SYS-001.2;AC-CFG-002;AC-CFG-003;AC-CFG-018;AC-CFG-020
- **Unidades afectadas:** SYS, CFG
- **Origen:** classic-system
- **Respuesta del Owner:** ACCEPTED, alternativa (a). Se aceptan ActorSystem::create_from_config(nombre, config) y config_settings(). La limitación relativa a la estrategia personalizada del guardián (por esta vía no se puede suministrar un registro de estrategias del usuario) es deuda funcional pendiente, no una excepción permanente de paridad. AC-CFG-003 y AC-CFG-020 se cierran sólo si se verifican sus criterios. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-SYS-8 — ActorSystem::create(name) lee la configuración de la aplicación y devuelve Result<ActorSystem, CreateError>

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:201, :271, :277-283 (:280 `ConfigFactory.load`), :322-328, :837-840, :855-860 ; commit 0fa203c8 (rama slice/classic-200-silent-2)
- **Alternativas:** (a) `create(name)` lee `application.conf` sobre la referencia y devuelve `Result<ActorSystem, CreateError>` (API incompatible) ; (b) mantener Q-SYS-7 (a): `create(name)` no lee configuración y devuelve `ActorError`
- **Recomendación:** [Clasificación: arquitectura (API pública)] (a). Decidida por el Owner (2026-11-30, owner-decisions.tsv). Reemplaza sólo la parte de Q-SYS-7 (a) sobre `create(name)`.
- **Filas afectadas:** AC-CFG-001 ; AC-SYS-001.2
- **Unidades afectadas:** SYS, CFG
- **Origen:** classic-system
- **Respuesta del Owner:** ACCEPTED: ActorSystem::create(name) lee la configuración de la aplicación (application.conf) como ActorSystem(name) de Pekko y devuelve Result<ActorSystem, CreateError> (cambio de API incompatible). Texto del Owner (2026-11-30): «Autorizo las siguientes decisiones: ... 2. Q-SYS-8: sí, registrar la decisión en owner-decisions.tsv con su justificación, evidencia upstream y alcance.» y, antes en la sesión, «acepto Q-SYS-8». Lo que sigue lo redacta quien registra y no es texto del Owner. Justificación: ActorSystem(name) de Pekko 2.0.0 carga la configuración de la aplicación; con Q-SYS-7 (a) create(name) no leía ninguna, así que un application.conf se ignoraba en silencio y config_settings() era None. Evidencia upstream (actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala): :201 (create(name) de Java = apply(name)), :271 y :322-328 (apply(name) llega a apply(name, setup) sin Config), :277-283 (:280 appConfig = la Config dada o ConfigFactory.load(cl); :283 crea y arranca el sistema), :837-840 (el nombre se comprueba en el constructor, después de cargar), :855-860 (la Config sobre defaultReference, amendSlf4jConfig y new Settings). Alcance: autoriza sólo la nueva conducta y la nueva firma de create(name): application.conf sobre la referencia, y los errores de carga, de nombre, de Settings y de deployer como CreateError. No autoriza: cambiar create_with_settings (sigue sin leer configuración); las alternativas (b) o (c) de Q-SYS-7; aceptar como excepción de paridad lo que ConfigFactory.load hace y la implementación no cubre (application.json y application.properties, propiedades del sistema, CONFIG_FORCE_, búsqueda en el class path, include) ni responder Q-CFG-14 o Q-CFG-16; cerrar o cambiar el estado de ninguna fila. Relación con Q-SYS-7 (a): reemplaza únicamente la parte de esa alternativa según la cual create «no lee ninguna Config» (y, por la firma, el error que devolvía, ActorError); se mantienen create_from_config, config_settings(), CreateError, create_with_settings sin Config (config_settings() sigue None en un sistema así creado), la deuda del registro de estrategias del guardián y la condición de cierre de AC-CFG-003 y AC-CFG-020. El registro de Q-SYS-7 no se edita. Estado del código al registrar: implementada en el commit 0fa203c8 (rama slice/classic-200-silent-2, evidencia en docs/evidence/slices/classic-200-silent.md de esa rama), no integrada en la base 198eca1b de este registro. Registrada en representación del Owner por su instrucción. (Owner (instrucción en la sesión), 2026-11-30)

### Q-SYS-9 — whenTerminated cuando la parada del scheduler se interrumpe

- **Estado:** aceptada
- **Evidencia:** ActorSystem.scala:1093,1193-1196,1354; Promise.resolve de Scala 2.13.18; golden SCH-RC-02
- **Alternativas:** (a) fallar como Pekko; (b) informar el error y completar con éxito
- **Recomendación:** (a).
- **Filas afectadas:** AC-SYS-005
- **Unidades afectadas:** SYS
- **Origen:** classic-system
- **Respuesta del Owner:** OWNER-SC1T-20261212. Registrada en representación del Owner por su instrucción. Texto del Owner (2026-12-12), completo: «AUTH-SC1T-01: Reproduce the observable Scala Boxed Exception wrapper, including its fully qualified class, message and original InterruptedException cause, supported by upstream and differential evidence.» «AUTH-SC1T-02: Reproduce replacement of an earlier termination outcome by the scheduler interruption, as demonstrated by upstream.» «AUTH-SC1T-03: Reopen AC-SYS-005, add A3 and regenerate the inventory externally.» «AUTH-SC1T-04: Keep fatal termination behavior unchanged within S-C1t. This is a scope restriction, not acceptance of the existing AC-SYS-015 divergence.» «Q-SYS-9 must distinguish upstream behavioral parity from authorized divergence.» «Do not extend these authorizations to other slices.» Lo que sigue lo redacta quien registra y no es texto del Owner. Paridad con upstream (AUTH-SC1T-01 y 02): la interrupción de la parada del scheduler hace fallar whenTerminated como Pekko 2.0.0; el envoltorio y la causa constan en ActorSystem.scala:1193-1196,1354, Promise.resolve de Scala 2.13.18 y SCH-RC-02; SCH-RC-02 observa además la sustitución de un éxito y ningún informe de error (conducta de upstream, no incluida en los textos AUTH), y la sustitución de un fallo anterior consta sólo por la fuente. AUTH-SC1T-03 es una acción de trazabilidad. Divergencia autorizada: ninguna. AUTH-SC1T-04 es una restricción de alcance: ante un fallo fatal Rakka completa la terminación y Pekko la deja pendiente; esa divergencia no está aceptada y corresponde a AC-SYS-015. Alcance: sólo S-C1t. No cambia la terminación normal, el timeout de parada ni la API pública, y no cierra AC-SCH-009 ni SCH-RC-*. (Owner (instrucción en la sesión), 2026-12-12)

### Q-SYS-11 — Error de la terminación del sistema y del registro tardío de un callback

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/system.rs (TerminationFuture, register_on_termination); crates/rakka-actor/src/actor/termination.rs:58,118-135; Q-SCH-15; criterio 4 del plan
- **Alternativas:** (a) TerminationError con GuardianFailed y SchedulerStopped, con la causa en source(), y un tipo aparte AlreadyTerminated para el registro tardío / (b) un único enum para ambos / (c) Failure en el futuro público
- **Recomendación:** (a). Failure queda fuera de la terminación, como pide el criterio 4, y la causa se lee con source(). El registro tardío no es un fallo de la terminación. Que un close() agotado sólo se informe no cambia (Q-SYS-10).
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** SYS
- **Origen:** classic-system
- **Respuesta del Owner:** Se aprueba (a), la recomendada. (Owner (instrucción en la sesión), 2026-12-18)

### Q-SYS-12 — Variantes de TerminationError sin productor en producción

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/system.rs (TerminationError, BubbleWalker::stop); crates/rakka-actor/src/actor/termination.rs:122-123; docs/evidence/slices/str-003-acceptance.md (criterio 10); revisión C4; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala:462-490; Q-SYS-11; Q-SCH-15
- **Alternativas:** (a) ampliar a ambas variantes la excepción del criterio 10 que Q-SCH-15 da a CloseError::Stopped, hasta que exista un productor (S-B1 para SchedulerStopped; un cambio del arranque del sistema para GuardianFailed) / (b) quitar GuardianFailed ahora y mantener SchedulerStopped como consecuencia de la excepción de Q-SCH-15; enmienda Q-SYS-11 (a), que nombra GuardianFailed, BubbleWalker::stop construye la variante para reflejar el completeWith de Pekko y necesitaría otro resultado, y dos tests la usan (guardian_termination_tests y scheduler_tests) / (c) quitar las dos variantes y dejar TerminationError sin variantes hasta que haya un productor
- **Recomendación:** (b). Q-SYS-11 aprobó la forma de TerminationError, pero el futuro de un guardián raíz que falla queda pendiente como en Pekko y no hay productor previsto para GuardianFailed: una excepción no tendría fecha de fin, y el criterio 10 manda quitar una variante sin productor. SchedulerStopped es la consecuencia directa de CloseError::Stopped, que ya tiene su excepción hasta S-B1. (a) evita tocar API pública ahora, a costa de una excepción sin fin para GuardianFailed; (c) la quita también donde sí habrá productor.
- **Filas afectadas:** AC-SYS (terminación)
- **Unidades afectadas:** SYS
- **Origen:** classic-system
- **Respuesta del Owner:** Se aprueba (b), la recomendada. (Owner (script de registro externo), 2026-12-18)

### Q-T-BEH-1 — Forma del tipo Behavior en Rust, setup re-ejecutable y reutilizacion del valor

- **Estado:** aceptada
- **Evidencia:** Pekko reutiliza el mismo valor Behavior en varios spawns y re-ejecuta setup en cada restart (actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/BehaviorSpec.scala:331-339; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:404; actor-typed/src/main/scala/org/apache/pekko/actor/typed/Behavior.scala:198-211); sin eso supervise/restart no puede recrear el Behavior. Requisitos observables que cualquier representacion debe cumplir (contrato en AT-BEH-007, R1-R3): reutilizar el mismo Behavior en actores independientes y volver a ejecutar la fabrica de setup en cada restart (actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:404; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:1145-1153, 1673-1691). El FnOnce propuesto antes en AT-BEH-001/AT-BEH-007 contradice R1 y R2.
- **Alternativas:** (a) enum Behavior<M> cerrado con Deferred(Arc<dyn Fn(&mut Ctx)->Behavior>) y Behavior: Clone via Arc; (b) Box<dyn FnOnce> y prohibir restart de esos Behaviors (rompe AT-BEH-023 y AT-SUP-005); (c) trait object Behavior con metodo clone_box.
- **Recomendación:** Clasificacion: arquitectura. Consecuencia observable: sin (a) un Behavior no puede reutilizarse ni reiniciarse (se rompen restart y AT-BEH-023). Bloquea AT-BEH-001, 004, 007, 011, 023 y AT-SUP-005/013; puede avanzar todo lo que no construye Behaviors (SIG, REF, STASH solo-estructura). | Recomendacion previa: (a). Es el unico que conserva restart y reutilizacion. Es una recomendacion: el Owner no la acepto; hasta que responda AT-BEH-001, AT-BEH-004 y AT-BEH-007 no se cierran y ninguna alternativa se considera adoptada.
- **Filas afectadas:** AT-BEH-001; AT-BEH-007; AT-BEH-011; AT-BEH-023; AT-SUP-005; AT-SUP-013
- **Unidades afectadas:** BEH; SUP
- **Origen:** typed-core
- **Respuesta del Owner:** aceptar (a). La caché de Props de 2.0.0 no se replica: es una optimización interna sin efecto observable. (Owner (respuesta al lote 01), 2026-11-18)

### Q-T-BEH-7 — Recepcion de mensajes tipados: que recibe el handler y como se envia

- **Estado:** aceptada
- **Evidencia:** crates/rakka-actor/src/actor/props.rs:28 (AnyMessage es Arc<dyn Any + Send + Sync>); crates/rakka-actor/src/actor/cell.rs:944 (el nucleo guarda un duplicado del mensaje durante el turno, asi que no se puede entregar M por valor sin copiarlo); Pekko entrega la misma referencia al handler, al monitor y a los routees (actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/InterceptorImpl.scala:138-141; actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/routing/PoolRouterImpl.scala:98-103); sonda de #864 contra el nucleo real en f09fa961, con sustitutos de Typed: rakka-pending-2026-12-19/CP-10, fuera del repositorio
- **Alternativas:** (a) Shared<M> por valor, con tell(M) y tell_shared(Shared<M>) como metodos separados / (b) vista prestada Msg<'_, M> con share() para guardarla / (c) &Shared<M> / (d) como (a), con un solo tell(impl Into<Shared<M>>), que pierde la inferencia de .into() (E0283) y la coercion de un cierre a Box<dyn ..> (E0277)
- **Recomendación:** (a). Clonar el handle nunca clona M; se conservan las restricciones Any + Send + Sync del nucleo. Consecuencias: guardar el handle retiene el mensaje completo y un recurso de un solo uso exige mutabilidad interior en el protocolo. No decide Fn o FnMut, la forma de ActorContext, ni el tipo ajeno (Q-T-ADP-4), y no afirma nada sobre el rendimiento.
- **Filas afectadas:** AT-BEH-008.1; AT-BEH-016; AT-BEH-017; AT-CTX-006; AT-CTX-008; AT-CTX-011; AT-REF-001; AT-STASH-001
- **Unidades afectadas:** BEH; CTX; REF; STASH
- **Origen:** typed-core
- **Respuesta del Owner:** Texto literal del Owner (ratificación de #864): «Como Owner ratifico la decisión técnica de CP-10 (#864): - Shared<M> por valor para la recepción de mensajes. - tell y tell_shared como métodos separados. - Sin exigir M: Clone. - Preservar las restricciones de Send y Sync. - Sin comprometer todavía Fn, FnMut ni ActorContext. Acepto el veredicto APPROVED_WITH_NON_BLOCKING_FINDINGS.» Y, como límites: «No decidir unilateralmente el tratamiento de tipos ajenos. No presentar los microbenchmarks como garantías del runtime.» Se adopta (a). (Owner (instrucción en la sesión), 2026-12-23)

### Q-T-SUP-3 — Backoff: maxRestarts 0/negativo y default de resetBackoffAfter segun doc Java

- **Estado:** aceptada con cambios
- **Evidencia:** Scaladoc de withMaxRestarts: 'Zero or negative disables the upper limit' (actor-typed/src/main/scala/org/apache/pekko/actor/typed/SupervisorStrategy.scala:329-333) vs codigo que solo trata -1 como ilimitado (actor-typed/src/main/scala/org/apache/pekko/actor/typed/internal/Supervision.scala:145-152, 335); Scaladoc Java de withResetBackoffAfter dice 'same value as minBackoff' (actor-typed/src/main/scala/org/apache/pekko/actor/typed/SupervisorStrategy.scala:322-326) vs codigo y spec (min+max)/2 (actor-typed/src/main/scala/org/apache/pekko/actor/typed/SupervisorStrategy.scala:82-86; actor-typed-tests/src/test/scala/org/apache/pekko/actor/typed/SupervisionSpec.scala:1117-1120).
- **Alternativas:** (a) seguir el codigo: solo -1 ilimitado, 0 y otros negativos fallan en la primera excepcion; resetBackoffAfter por defecto (min+max)/2; (b) seguir el Scaladoc: <=0 desactiva el limite.
- **Recomendación:** Clasificacion: incertidumbre parcialmente resuelta; el caso maxRestarts<=0 requiere medicion con el oraculo y luego decision. Resuelto por lectura: el default de resetBackoffAfter es (min+max)/2 (spec :1117-1120; el Scaladoc Java es erroneo). Para maxRestarts: el codigo trata solo -1 como ilimitado (Supervision.scala:145-152, 335) y ningun spec afirma 0 ni negativos; la medicion con el oraculo (withMaxRestarts(0)) decidira la lectura de Pekko, y solo si el oraculo contradice al codigo leido hace falta al Owner. Bloquea AT-SUP-007.3; AT-SUP-007.2 puede avanzar. | Recomendacion previa: (a) para el default de resetBackoffAfter (lo afirma el spec); para maxRestarts <=0 pedir decision: no hay spec que afirme ninguna de las dos lecturas.
- **Filas afectadas:** AT-SUP-007.2; AT-SUP-007.3
- **Unidades afectadas:** SUP
- **Origen:** typed-core
- **Respuesta del Owner:** aceptar (a) para el default (min+max)/2. Para maxRestarts <= 0 manda el código, no el Scaladoc; condición: confirmarlo con el oráculo antes de implementar AT-SUP-007.3. (Owner (respuesta al lote 01), 2026-11-18)

### Q-TK-1 — Entrega síncrona del testActor (CallingThreadDispatcher) en TestKit/TestProbe

- **Estado:** aceptada
- **Evidencia:** TestKit.scala:189-193 crea el testActor con CallingThreadDispatcher; TestProbeSpec.scala:32-39 hace `expectMsg(0.millis, ..)` inmediatamente tras `ask`/tell y afirma `future.isCompleted == true` tras responder. Cierre 2026-10-31 (leídos CallingThreadDispatcher.scala completo, CallingThreadDispatcherModelSpec y ActorModelSpec:278-508): el testActor se crea con CallingThreadDispatcher (TestKit.scala:189-193); la entrega síncrona se apoya en register->runQueue, dispatch->runQueue y un candado reentrante por actor con colas por hilo (CallingThreadDispatcher.scala:183-338). Es implementable en Rust (ver AC-TK-006.2, Equivalente Rust).
- **Alternativas:** (a) dispatcher inline obligatorio para TestActor (misma semántica que Pekko); (b) entrega asíncrona con expectMsg que sondea y cambiar los specs portados; (c) ambos, con inline por defecto; (d) TestProbe como ref especial que empuja directamente a su cola en el hilo del emisor (misma entrega observable, sin path /system/testActor ni ciclo de vida de actor)
- **Recomendación:** [Clasificación: arquitectura] (a): sin ella no se portan 1:1 los specs que usan expectMsg(0.millis). Consecuencias observables: sin entrega síncrona fallan 1:1 los specs con expectMsg(0.millis, ..) y `future.isCompleted` tras responder (TestProbeSpec.scala:32-57, TestActorRefSpec.scala:224-230, ExecutionContextSpec.scala:168-185). Bloquea: AC-TK-001.1, AC-TK-002.1, AC-TK-006.1, AC-TK-006.2 y el port de los specs que usen testActor/TestProbe con 0 ms. Puede avanzar: el resto de AC-SYS/AC-EVT/AC-TK y los specs con esperas no nulas (con sondeo, opción b).
- **Filas afectadas:** AC-TK-001.1 ; AC-TK-002.1 ; AC-TK-006.2 ; AC-TK-006.1 ; AC-TK-007
- **Unidades afectadas:** TK ; DSP
- **Origen:** classic-system
- **Respuesta del Owner:** aceptar (a): dispatcher inline obligatorio para el testActor. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-1 — Negativos y rango de Timeout

- **Estado:** rechazada
- **Evidencia:** docs/superpowers/plans/2026-10-30-ac-util-core.md (Preguntas abiertas, Q-UTIL-1): `FiniteDuration` es un `Long` de nanosegundos con signo entre -(2^63-1) y 2^63-1; `Timeout(-5.millis)` es válido y `ask` lo rechaza después (AC-ASK-001, ≤0). `std::time::Duration` no tiene negativos y llega a ~584 mil años. `Timeout.create(ofSeconds(Long.MAX_VALUE))` lanza `ArithmeticException: long overflow` en Pekko y tampoco se reproduce.
- **Alternativas:** (a) quedarse con `std::time::Duration` y que `ask` reciba un `Timeout` siempre positivo, documentando que `Timeout(-5.millis)` no se puede construir (lo implementado); (b) tipo `FiniteDuration` propio con `i64` nanosegundos, exacto pero hay que reimplementar la aritmética; (c) `Timeout::new` falible que rechace lo que Pekko no puede construir.
- **Recomendación:** (a) hasta que AC-ASK necesite el caso. Sin respuesta del Owner la fila AC-UTIL-001 queda `partial`.
- **Filas afectadas:** AC-UTIL-001
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** rechazar: la recomendación (a) (std::time::Duration, sólo valores positivos) NO se adopta. ALTERNATIVA ELEGIDA Y VIGENTE: preservar el dominio de Pekko, es decir (b) en su variante mínima (i64 nanosegundos con signo, sin biblioteca de aritmética) con (c) constructores falibles que rechazan lo que Pekko rechaza; admite duraciones negativas, cero y positivas en [-(2^63-1), 2^63-1] ns (Long.MinValue fuera). La restricción a positivos no se acepta como adaptación al lenguaje. No decide Q-UTIL-2, Q-UTIL-3, Q-UTIL-4 ni Q-UTIL-5 (Owner (instrucción en la sesión), 2026-10-31)

### Q-UTIL-2 — toString de Timeout conserva la unidad

- **Estado:** aceptada
- **Evidencia:** docs/superpowers/plans/2026-10-30-ac-util-core.md (Q-UTIL-2): Pekko imprime `Timeout(100 milliseconds)` o `Timeout(0 days)`: el `FiniteDuration` recuerda la unidad con que se construyó, aunque `Timeout(1000.millis) == Timeout(1.second)`. `std::time::Duration` no la recuerda.
- **Alternativas:** (a) `Debug` derivado (`Timeout(100ms)`) sin prometer el formato de Pekko (lo implementado); (b) guardar la unidad junto con el valor (rompe la igualdad por valor o exige un `PartialEq` manual).
- **Recomendación:** (a): sólo aparece en logs. Sin respuesta del Owner la fila AC-UTIL-001 queda `partial`. [Cierre documental 2026-10-31] Clasificación: representación (toString). Bloquea: cierre de AC-UTIL-001 (TO-STR-*); puede avanzar: resto de AC-UTIL-001.
- **Filas afectadas:** AC-UTIL-001
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-3 — null y mensajes diferidos en PekkoException y requiring

- **Estado:** aceptada
- **Evidencia:** docs/superpowers/plans/2026-10-30-ac-util-core.md (Q-UTIL-3): `new PekkoException(null)` tiene `getMessage == null` y se imprime sin `: `; `requiring(cond, null)` da `requirement failed: null`. Con `&str`/`impl Display` no se puede expresar `null`. Igual que Q-PATH-4.
- **Alternativas:** (a) aceptarlo como diferencia de lenguaje (única alternativa registrada en el plan).
- **Recomendación:** (a), igual que Q-PATH-4. Sin respuesta del Owner las filas afectadas quedan `partial`. [Cierre documental 2026-10-31] Clasificación: DIVERGENCIA DE LENGUAJE (null). Bloquea: cierre de AC-UTIL-002.3/004.1/004.2; puede avanzar: el resto.
- **Filas afectadas:** AC-UTIL-002.3; AC-UTIL-004.1; AC-UTIL-004.2
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-4 — Jerarquía de excepciones y OnlyCauseStackTrace

- **Estado:** aceptada
- **Evidencia:** docs/superpowers/plans/2026-10-30-ac-util-core.md (Q-UTIL-4): (i) `ConfigurationException` es subclase de `PekkoException`: un `catch PekkoException` la atrapa; con tipos separados no. (ii) `OnlyCauseStackTrace` sólo cambia qué stack trace imprime la JVM; los errores de Rust no llevan stack trace.
- **Alternativas:** (a) tipos separados y un `From<ConfigurationException> for PekkoException` (pierde `java_class`) cuando algún consumidor lo pida; (b) un único `enum PekkoError`; (c) un trait común. Para (ii) el plan propone excluir `OnlyCauseStackTrace` y documentarlo.
- **Recomendación:** (i) (a); (ii) excluirlo y documentarlo. La exclusión de `OnlyCauseStackTrace` requiere autorización explícita del Owner (A-5). Sin respuesta las filas quedan `partial`. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA (jerarquía de errores) + EXCLUSIÓN propuesta (OnlyCauseStackTrace). Bloquea: AC-UTIL-004.2/.3 (cierre); puede avanzar: AC-UTIL-004.1.
- **Filas afectadas:** AC-UTIL-004.2; AC-UTIL-004.3
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (i-a). Autoriza excluir OnlyCauseStackTrace. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-5 — Done propio o ()

- **Estado:** aceptada
- **Evidencia:** docs/superpowers/plans/2026-10-30-ac-util-core.md (Q-UTIL-5), inventario AC-UTIL-003.1: se implementó `pub struct Done;`; la fila queda `partial` hasta decidir. Java expone `getInstance()` y `done()`.
- **Alternativas:** (a) `pub struct Done;` (lo implementado); (b) `()`.
- **Recomendación:** Sin recomendación registrada en el plan: lo implementado (a) es un estado, no una decisión aceptada. La fila AC-UTIL-003.1 queda `partial`. [Cierre documental 2026-10-31] Clasificación: representación (Done). Bloquea: cierre de AC-UTIL-003.1/.2 (estado `partial`); puede avanzar: el resto.
- **Filas afectadas:** AC-UTIL-003.1
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a): pub struct Done. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-6 — Version.compareTo es asimétrico cuando un lado no tiene calificador (rest vacío) y el otro sí

- **Estado:** rechazada
- **Evidencia:** util/Version.scala:170-175: `if (rest=="" && other.rest!="") diff=1` seguido de un `if (other.rest=="" && rest!="") diff=-1 else diff=rest.compareTo(other.rest)` independiente; con rest="" y other.rest="M1" el `else` sobrescribe a 1 con "".compareTo("M1") < 0. VersionSpec.scala:56-64 sólo prueba `1.2-M1 < 1.2.0` (lado con calificador a la izquierda). Sin ejecutar con el jar: hipótesis a confirmar. [Cierre documental 2026-10-31] CONFIRMADO midiendo con el jar 1.7.1 (JDK 11, ORACLE=jars tools/oracle/run.sh): Version("1.2.0").compareTo(Version("1.2-M1")) = -2 y Version("1.2-M1").compareTo(Version("1.2.0")) = -1 (ambos negativos); 1.2.0 vs 1.2.0-RC1 = -3 y 1.2.0-RC1 vs 1.2.0 = -1.
- **Alternativas:** (a) reproducir exactamente (bug-compatible) y fijarlo con un test del jar; (b) corregir para que sea antisimétrico (1.2.0 > 1.2-M1) y registrar la diferencia; (c) no portar Version.compareTo y usar semver.
- **Recomendación:** Confirmar primero con el jar (escenario nuevo en tools/oracle). Si se confirma, (a) hasta que el Owner decida: cualquier diferencia no autorizada es regresión (AGENTS.md). [Cierre documental 2026-10-31] Clasificación: la incertidumbre se resolvió leyendo y midiendo (defecto confirmado); lo que queda es una DIVERGENCIA FUNCIONAL candidata que sólo el Owner puede autorizar (bug-compatible vs corregir). Consecuencias observables: con (a) una versión final 1.2.0 compara MENOR que 1.2-M1 (ManifestInfo.checkSameVersion y PekkoVersion eligen la 'más alta' con max); con (b) 1.2.0 > 1.2-M1. Bloquea: la implementación de la comparación con calificador (AC-UTIL-005.2 A5/A8) y la elección de la versión más alta en AC-UTIL-016.9; puede avanzar: parseo, igualdad, comparación numérica y dynver (A1-A4, A6-A7).
- **Filas afectadas:** AC-UTIL-005.2
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** rechazar (a) bug-compatible de 1.7.1. Elegido: seguir el comportamiento corregido de 2.0.0 (1.2.0 > 1.2.0-M1). Condición: medirlo con el jar 2.0.0 antes de implementarlo. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-7 — toRootLowerCase: tabla de minúsculas de Unicode distinta entre JDK y Rust

- **Estado:** aceptada
- **Evidencia:** util/Helpers.scala:40 usa String.toLowerCase(Locale.ROOT); el oráculo corre con JDK 11 (Unicode 10) y Rust 1.96 usa Unicode más nuevo (plan AC-UTIL, decisión 6). [Cierre documental 2026-10-31] Medido con el jar (JDK 11): toRootLowerCase("\u1C90") devuelve U+1C90 (sin cambio; el carácter es de Unicode 11). La salida de Pekko depende de la JDK que lo ejecute (JDK 17 = Unicode 13, JDK 21 = Unicode 15), de modo que no existe una única referencia 'Unicode de Pekko'.
- **Alternativas:** (a) usar `str::to_lowercase` y declarar la diferencia para caracteres posteriores a Unicode 10; (b) tabla propia congelada a Unicode 10; (c) tabla del JDK 21 (referencia del port de URI).
- **Recomendación:** (a): los consumidores (log-dead-letters, niveles de log) sólo reciben ASCII en la práctica. [Cierre documental 2026-10-31] Clasificación: representación que conserva el contrato en la práctica (los consumidores son ASCII) con una divergencia menor y acotada; la opción (c) es inviable como 'referencia' porque Pekko no fija la versión de Unicode. Consecuencias observables: sólo para caracteres añadidos después de la JDK usada (p. ej. U+1C90 -> U+10D0 en Rust). Bloquea: nada; puede avanzar: AC-UTIL-002.2 con (a) y el golden limitado a Unicode <= 10 (como ahora).
- **Filas afectadas:** AC-UTIL-002.2
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-8 — Semántica de cadenas por unidades UTF-16 (Glob, makePattern, WildcardIndex)

- **Estado:** aceptada
- **Evidencia:** util/Glob.scala:43-72 recorre `charAt` (unidades UTF-16): `?` consume una unidad, no un punto de código; Helpers.makePattern usa `.` de java.util.regex que no cruza terminadores de línea (Helpers.scala:44-45) mientras Glob.matches sí; WildcardIndex.scala:87-89 elige entre `prefix*` solapados según el orden de iteración de un HashMap de Scala. GlobSpec.scala:60-73 sólo compara sobre {a,b,*,?}. [Cierre documental 2026-10-31] Medido con el jar: Glob.matches("a?b","a\nb") = true, Glob.matches("a*b","a\nb") = true, Glob.matches("a?b","a\u0085b") = true, pero makePattern("a?b") rechaza "a\nb" y "a\u0085b" y makePattern("a*b") rechaza "a\nb". Par sustituto: makePattern("a?b") acepta "a\uD83D\uDE42b" (un punto de código) y Glob.matches("a?b", ...) = false (Glob.matches("a??b", ...) = true). Uso en producción: ActorSelection.scala:364 (`pattern = Helpers.makePattern`, usado por SelectChildPattern) y :369 (`Glob.matches`, el que decide).
- **Alternativas:** (a) operar sobre `&[u16]` (idéntico a Java, incluidos pares sustitutos); (b) sobre `char` de Rust (distinto para caracteres fuera del BMP); (c) igual que (a) y fijar el orden de `prefix*` por inserción; documentar la diferencia de saltos de línea.
- **Recomendación:** (c): los nombres válidos de actor son ASCII/%XX (ActorPath.scala:127-148) y los patrones de selección vienen del usuario; la diferencia de saltos de línea debe decidirla el Owner. [Cierre documental 2026-10-31] Clasificación: representación (UTF-16 vs char) + divergencia funcional ya existente DENTRO de Pekko (Glob y makePattern difieren en saltos de línea y pares sustitutos). Resuelto por medición: la semántica contractual en producción es la de Glob.matches (UTF-16, sin terminadores de línea especiales); makePattern sólo se conserva como definición histórica. Consecuencias observables: nombres de actor con caracteres fuera del BMP o con saltos de línea (los nombres válidos son ASCII/%XX, ActorPath.scala:127-148, así que sólo afecta a patrones de selección arbitrarios). Bloquea: nada si se adopta (a) o (c) con Glob como referencia; el Owner sólo debe autorizar que makePattern NO se reproduzca bit a bit (AC-UTIL-023).
- **Filas afectadas:** AC-UTIL-009, AC-UTIL-016.6, AC-UTIL-023, AC-CFG-012.2 [asociacion explicita por contrato, cierre P05: AC-UTIL-016.15]
- **Unidades afectadas:** UTIL, CFG
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (c). Autoriza no reproducir makePattern bit a bit. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-9 — PrettyDuration: `%.4g` de java.util.Formatter y representación de infinitos/indefinido

- **Estado:** aceptada
- **Evidencia:** util/PrettyDuration.scala:51-55,57-59: `"%.{p}g"` con Locale.ROOT; el %g de Java usa notación científica cuando el valor redondeado >= 10^precisión (p. ej. 10000 d) y difiere del %g de C/Rust; Duration.Inf/MinusInf/Undefined son valores de scala.concurrent.duration.Duration, que `std::time::Duration` no tiene. PrettyDurationSpec.scala:25-57 fija 10 casos + 3 sin números. [Cierre documental 2026-10-31] Medido con el jar: 10000 days -> `1.000e+04 d`, 99999 days -> `1.000e+05 d`, 1 day -> `1.000 d`, 1500 microseconds -> `1.500 ms`, Duration.Inf -> `∞ (infinity)`. Consumidores: AsyncDnsResolver.scala:37,146 y DeadLetterListener.scala:31,99 (sólo mensajes de log).
- **Alternativas:** (a) implementar el %g de Java a mano y un enum `PekkoDuration { Finite, Inf, MinusInf, Undefined }`; (b) limitar a los casos del spec y documentar el resto; (c) delegar a un crate de formateo.
- **Recomendación:** (a), validado contra un escenario del oráculo con valores grandes y pequeños. [Cierre documental 2026-10-31] Clasificación: representación (reimplementar %.4g de Java; la regla observable es: notación científica con exponente de dos dígitos cuando el valor redondeado a 4 cifras significativas es >= 10^4). Resuelto por medición; no requiere al Owner salvo que se prefiera (b) (limitar a los casos del spec). Consecuencias observables: sólo texto de logs. Bloquea: nada; puede avanzar: AC-UTIL-016.5 con (a) y el golden por crear.
- **Filas afectadas:** AC-UTIL-016.5
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-10 — Estructuras concurrentes e identidad (Index, Switch, TokenBucket, colas, identityHashCode, timestamp)

- **Estado:** aceptada
- **Evidencia:** Index.scala:23-199 (ConcurrentSkipListSet por clave, iteración débilmente consistente, isEmpty con falsos negativos), LockUtil.scala:29-155 (synchronized), TokenBucket.scala:19-91 (aritmética con wrap-around), Helpers.scala:47-69 (identityHashCode), Helpers.scala:108-113 (zona horaria del sistema).
- **Alternativas:** (a) Mutex + estructuras estándar, iteración sobre instantánea; (b) mapas concurrentes lock-free; (c) fijar una API mínima por consumidor real y diferir el resto.
- **Recomendación:** (a) con tests portados 1:1 (IndexSpec, SwitchSpec, TokenBucketSpec); id de identidad = dirección del Arc o contador. [Cierre documental 2026-10-31] Clasificación: arquitectura (modelo de concurrencia de las estructuras). Consecuencias observables: iteración débilmente consistente de Index y semántica de Switch/BoundedBlockingQueue (AC-UTIL-012: 79 casos con eventos de señal). Hallazgos del cierre: MessageBuffer/MessageBufferMap y las colas LRU/LFU (AC-UTIL-010, 017.*) NO son thread-safe por contrato (no aplican). Bloquea: AC-UTIL-012 y AC-UTIL-013 (colas bloqueantes) hasta fijar Q-X-4; puede avanzar: AC-UTIL-010, 011, 017.*.
- **Filas afectadas:** AC-UTIL-007, 008, 010, 011, 012, 013, 015.1, 024, 025
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a). (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-11 — Elementos propios de la JVM o de Scala sin equivalente natural en Rust (propuesta de equivalente; no exclusión)

- **Estado:** aceptada con cambios
- **Evidencia:** util/LockUtil.scala:19-27 (ReentrantGuard, deprecado), util/TypedMultiMap.scala, util/JavaVersion.scala, util/Reflect.scala, util/LineNumbers.scala, util/BoxedType.scala, java/org/apache/pekko/annotation/*.java, java/org/apache/pekko/util/Unsafe.java, mima-filters, shims de Scala 2.12/2.13/3 (scala-2.13/util/*Converters.scala), cachés de cluster (FrequencySketch...).
- **Alternativas:** (a) cada fila se mantiene en alcance con un equivalente Rust documentado (atómicos, `pub(crate)`, traits sellados, semver) y la diferencia observable anotada; (b) proponer al Owner excluirlas explícitamente fila por fila.
- **Recomendación:** (a) ahora; (b) sólo con aprobación explícita del Owner (nada se excluye sin autorización). [Cierre documental 2026-10-31] Clasificación: mezcla de representación (Option<T>, atómicos, pub(crate), semver-checks) y EXCLUSIÓN DE ALCANCE (sólo si el Owner la aprueba fila por fila). Cierre documental: cada fila afectada (AC-UTIL-014, 015.2, 016.1-.4, .7, .8, .9, .11-.15, .18, 017.*, 018.*, 019, 020, 021, 022) tiene ahora un efecto observable identificado y una representación Rust; ninguna se excluye. Candidatas a exclusión explícita (requieren aprobación): AC-UTIL-016.7 (findMarker/findClassLoader/getCallerClass), 016.12 (ClassLoaderObjectInputStream), 016.13 (BoxedType), 018.3 (ccompat), 021 (MiMa, sustituible por cargo-semver-checks). Bloquea: nada; puede avanzar: el resto con (a).
- **Filas afectadas:** AC-UTIL-014, 015.2, 016.*, 017.*, 018.*, 019, 020, 021, 022 [asociacion explicita por contrato, cierre P05: AC-UTIL-016.1, AC-UTIL-016.2, AC-UTIL-016.3, AC-UTIL-016.8, AC-UTIL-016.9, AC-UTIL-016.10, AC-UTIL-016.11, AC-UTIL-016.13, AC-UTIL-016.14, AC-UTIL-016.18, AC-UTIL-018.1, AC-UTIL-018.2, AC-UTIL-018.4, AC-UTIL-018.5, AC-UTIL-019]
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a) con la lista actualizada a 2.0.0. ReentrantGuard y ccompat se marcan como "eliminado en 2.0.0", no como exclusión. Crear filas para Clock y SWARUtil. Las exclusiones candidatas 016.7, 016.12, 016.13 y 021 NO quedan autorizadas: el Owner decide aparte tras una línea por cada una con lo que se pierde. RESPUESTA POSTERIOR (2026-11-18): se autoriza excluir AC-UTIL-016.7 (cubierto por el registro de Q-X-2), AC-UTIL-016.12 y AC-UTIL-016.13. AC-UTIL-021 NO es exclusión: su equivalente es cargo-semver-checks, que entra en los gates a partir del primer release (anotado en la fila y en AGENTS.md). Las filas excluidas no cuentan como done: progress.md las muestra como excluded y calcula los porcentajes sobre las filas en alcance. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-12 — Alcance y representación de ByteString/ByteIterator/ByteStringBuilder

- **Estado:** aceptada
- **Evidencia:** scala-2.13/util/ByteString.scala:31,867,1164,1254 y ByteIterator.scala:26-430; ByteStringSpec.scala:360 (140 tests según inventario). Lo consumen IO (AC-IO-*) y serialización (AC-SER-*) que están en alcance. [Cierre documental 2026-10-31] Contrato extraído (AC-UTIL-006.1-.8, 022): ver bloques. Operaciones que condicionan la representación: recortes sin copia, `++` sin copia, `compact`/`isCompact`, `asByteBuffers` por fragmento, `toArrayUnsafe` sin copia en un fragmento, igualdad y `hashCode` por contenido, `toString` con tope de 100 bytes, serialización Java (identidades 0/1/2), builder con temporal y fragmentos, iterador mutable con `clone`.
- **Alternativas:** (a) newtype sobre `bytes::Bytes` (dependencia externa); (b) rope propio sin dependencias (el crate no tiene dependencias hoy); (c) ByteString = `Bytes` + traits para el builder/iterator.
- **Recomendación:** Decidir antes de empezar IO/SER; no bloquea UTIL/CFG/PATH/EXT. [Cierre documental 2026-10-31] Clasificación: ARQUITECTURA/dependencia externa (bytes, base64, encoding_rs). Con la extracción completada, la comparación es posible: (a) bytes::Bytes cubre recortes y clone baratos, un solo fragmento (isCompact deja de distinguir ropes; 'asByteBuffers' devolvería un solo trozo); (b) rope propio conserva fragmentos (isCompact, asByteBuffers y la fusión de ByteString1 contiguos son reproducibles) sin dependencias. Recomendación: (c) = Bytes + traits, con una lista de fragmentos sólo si IO la necesita (writev). Consecuencias observables: asByteBuffers/isCompact; alcance de charsets distintos de UTF-8. Bloquea: AC-UTIL-006.* y AC-UTIL-022 (impl) y, por dependencia, AC-IO-*/AC-SER-*; puede avanzar: toda UTIL/CFG/PATH/EXT sin ByteString.
- **Filas afectadas:** AC-UTIL-006.*, AC-UTIL-022
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (c): newtype sobre bytes::Bytes, con lista de fragmentos sólo si IO la necesita. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-13 — Helpers.isWindows deriva de `os.name` contiene "win"

- **Estado:** aceptada
- **Evidencia:** util/Helpers.scala:42; consumidores: LightArrayRevolverScheduler.scala:67,120, io/Tcp.scala:640, io/dns/DnsSettings.scala:113. [Cierre documental 2026-10-31] Medido con el jar en macOS (JDK 11): os.name = "Mac OS X" y Helpers.isWindows = false.
- **Alternativas:** (a) `cfg!(windows)` (comportamiento esperado); (b) reproducir la heurística de subcadena sobre `std::env::consts::OS`.
- **Recomendación:** (a). [Cierre documental 2026-10-31] Clasificación: representación (plataforma real). Consecuencias observables: sólo si un JVM informara os.name con 'win' sin ser Windows (ninguno conocido). Bloquea: nada; (a) es suficiente.
- **Filas afectadas:** AC-UTIL-026
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar tal cual la recomendación (lista ACEPTAR EN BLOQUE del lote 01). Criterio general del Owner: paridad con Pekko 2.0.0; donde 2.0.0 cambió respecto de 1.7.1, se sigue 2.0.0. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-14 — Reproducir scala.util.hashing.MurmurHash3 y los hashCode de Scala/Java donde un valor observable depende de ellos

- **Estado:** aceptada
- **Evidencia:** FrequencySketch.scala:79,201 usan MurmurHash3.stringHash(value, 135283237), mixLast y finalizeHash; FrequencySketchSpec.scala:25-90 afirma valores exactos (size == 6, size == 500 tras el reinicio) que sólo son estables con el hash exacto o sin colisiones; ByteString.hashCode es el de Seq[Byte] (medido: `ByteString("abc")` = -1431565476, vacío = 473519988); ImmutableIntMap.hashCode = Arrays.hashCode (medido 1281 para {10->10}); HashCode.scala (medido 856 para (23, 5)); Address/ActorPath hashCode (Q-PATH-3); FastFrequencySketch usa `value.hashCode` (String.hashCode de Java, UTF-16). scala-library no está en upstream/pekko: el comportamiento se conoce sólo por el jar.
- **Alternativas:** (a) portar MurmurHash3 (stringHash, mixLast, finalizeHash, seqHash) y String.hashCode de Java exactos y validarlos con un golden del jar; (b) usar cualquier hash y relajar los tests exactos a las cotas estadísticas que el spec ya usa en otros casos; (c) crate de hash externo sin garantía de igualdad con Scala.
- **Recomendación:** (a) para FrequencySketch/FastFrequencySketch (los tests de Pekko afirman valores exactos); (b) para ByteString/ImmutableIntMap/Address/ActorPath mientras ningún consumidor guarde o compare el valor numérico (coincide con Q-PATH-3 (a)). Consecuencias observables: sólo en estructuras de caché de cluster-sharding y en hashCode explícitos; con (b) los valores exactos del spec dejan de coincidir. Bloquea: AC-UTIL-017.1 (impl exacta); puede avanzar: el resto de AC-UTIL-017.* y AC-UTIL-006.*.
- **Filas afectadas:** AC-UTIL-017.1, AC-UTIL-006.1, AC-UTIL-016.4, AC-UTIL-016.15, AC-PATH-001, AC-PATH-014
- **Unidades afectadas:** UTIL, PATH
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a) para FrequencySketch, incluida la validación de desbordamiento de 2.0.0, y (b) para el resto. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-15 — MessageBufferMap.drop con un id ausente: NullPointerException de Pekko vs 0 mensajes

- **Estado:** aceptada
- **Evidencia:** MessageBuffer.scala:265-272: `val entries = bufferMap.get(id); if (entries.nonEmpty) ...` sin comprobar null; medido con el jar: `new MessageBufferMap[String].drop("x", "r", null)` lanza NullPointerException (antes de tocar deadLetters). Ningún test de MessageBufferSpec cubre `drop`. Consumidor: cluster-sharding Shard.scala (fuera de estos módulos).
- **Alternativas:** (a) reproducir el NPE (panic en Rust); (b) devolver 0 sin enviar nada y registrar la diferencia; (c) devolver Option/Result.
- **Recomendación:** (b): un NPE por id ausente es un defecto evidente (el resto de operaciones del mapa toleran ids ausentes: getOrEmpty/remove/contains) y ningún test lo afirma; pero cualquier diferencia con Pekko requiere autorización. Consecuencias observables: sólo cuando un consumidor llama a drop con un id que nunca tuvo mensajes. Bloquea: nada (AC-UTIL-010 puede cerrarse con (b) documentado); puede avanzar: todo AC-UTIL-010.
- **Filas afectadas:** AC-UTIL-010
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (b): devolver 0. Autoriza la divergencia con Pekko; queda documentada. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-16 — Representación del texto de origen de closures de Typed (equivalente de LineNumbers)

- **Estado:** aceptada
- **Evidencia:** LineNumbers.scala:28-76 (API) y su uso en BehaviorImpl.scala:117,131,149,171 e InterceptorImpl.scala:234,245 (toString `Receive(<archivo:líneas>)`); LineNumberSpec fija rangos (22-22, 24-24, 29-31, 35-36; Java 29-29, 34-35, 40-45) que dependen del compilador de Scala/Java; Rust no tiene bytecode.
- **Alternativas:** (a) #[track_caller] / Location::caller() en los constructores para mostrar `archivo:línea` (un solo número); (b) std::any::type_name::<F>() del closure; (c) excluir el texto (Debug opaco).
- **Recomendación:** (a) con fallback a (b). Consecuencias observables: el texto de Debug/Display de Behavior e interceptores deja de coincidir con Pekko (rangos y nombres de archivo de compilación); los tests portados de Typed que comparen ese texto deben fijar el formato propio. Bloquea: AC-UTIL-016.8 (impl) y los tests de toString de Typed; puede avanzar: el resto.
- **Filas afectadas:** AC-UTIL-016.8
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar. (Owner (respuesta al lote 01), 2026-11-18)

### Q-UTIL-17 — toString / Display de PekkoException y ConfigurationException: con o sin nombre de clase

- **Estado:** aceptada
- **Evidencia:** Pekko 2.0.0 (oráculo EX-TS-01..03, casos medidos el 2026-11-18): `new PekkoException("boom").toString` = `org.apache.pekko.PekkoException: boom`; `ConfigurationException` = `org.apache.pekko.ConfigurationException: bad`; con mensaje vacío `org.apache.pekko.PekkoException: `. Hoy el `Display` de Rust imprime sólo el mensaje (`java_class()` da el nombre simple).
- **Alternativas:** (a) `Display` = sólo el mensaje, como es convención en Rust, y `java_class()`/`java_name()` para quien quiera el nombre; (b) `Display` = `<nombre calificado JVM>: <mensaje>`, como `Throwable.toString`.
- **Recomendación:** (a): lo que consumen los usuarios de un crate Rust es el mensaje; el nombre de clase está disponible aparte. Es una diferencia observable con Pekko: requiere autorización del Owner (A-4); sin respuesta AC-UTIL-004.1 queda `partial`.
- **Filas afectadas:** AC-UTIL-004.1; AC-UTIL-004.2
- **Unidades afectadas:** P02
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a): Display de PekkoException y ConfigurationException muestra sólo el mensaje; java_class() queda aparte. (Owner (respuesta tras P02), 2026-11-18)

### Q-UTIL-20 — Cierre de las filas de equivalencia (OptionVal, ConstantFun, Collections, Unused, anotaciones de API) sin tipo ni oraculo propios

- **Estado:** aceptada
- **Evidencia:** util/OptionVal.scala:23-94, util/ConstantFun.scala:26-91, util/Collections.scala:22-94 y las cuatro anotaciones de java/org/apache/pekko/annotation: en 2.0.0 siguen sin test propio salvo ConstantFunJavaTest (A1/A2: identidad por referencia, inobservable en Rust); util/Unused.scala no existe en 2.0.0; Collections.EmptyImmutableSeq.iterator ya es Iterator.empty de Scala (el mensaje 'next on empty iterator' es de la biblioteca de Scala y lo observa ByteIterator, P04) y 2.0.0 anade IterableOps.collectToImmutableSeq (sin consumidores en main).
- **Alternativas:** (a) cerrar OptionVal, ConstantFun, Unused y las anotaciones como `done` con equivalente documentado (Option<T>, closures/std::convert::identity, prefijo `_`, visibilidad/traits sellados/cargo-semver-checks) y sin oraculo, y cerrar Collections junto con ByteIterator (P04); (b) escribir tipos propios (OptionVal, constantes de ConstantFun, EmptyImmutableSeq) y caracterizarlos con oraculo aunque no tengan consumidor; (c) excluir alguna fila (requiere autorizacion explicita).
- **Recomendación:** (a): Q-UTIL-11 (a) ya acepta el equivalente documentado; falta confirmar que ello basta para cerrar `impl`/`validation` sin casos grabados porque las aserciones A# son 'no afirmadas por spec' o inobservables en Rust.
- **Filas afectadas:** AC-UTIL-016.1, AC-UTIL-016.2, AC-UTIL-016.3, AC-UTIL-016.18, AC-UTIL-019
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED (a). Utilizar los equivalentes idiomáticos de Rust, documentando la correspondencia semántica con Pekko. No implementar tipos auxiliares de Scala innecesariamente. Verificar los cinco contratos candidatos antes de cerrarlos. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-UTIL-21 — Selección entre entradas `prefix*` solapadas de WildcardIndex (orden del HashMap de Scala)

- **Estado:** aceptada con cambios
- **Evidencia:** WildcardIndex.scala:87-89 (`wildcardSuffixChildren.collectFirst { case (key, branch) if nextElement.startsWith(key) => branch }` sobre un `HashMap[String, WildcardTree]`): con dos prefijos que ambos son prefijo del elemento (p. ej. `a*` y `ab*` para `abc`) gana el que el HashMap de Scala itera primero, que depende de `String.hashCode` y de la estructura del trie; ningún spec lo afirma (AC-UTIL-009 A7).
- **Alternativas:** (a) gana el prefijo más largo (el más específico), y a igual longitud el insertado primero: determinista; (b) gana el primero insertado (lo que hay hoy); (c) reproducir el orden de iteración del HashMap de Scala (String.hashCode y orden del CHAMP trie).
- **Recomendación:** (a): es el único criterio que un usuario puede predecir y coincide con "la entrada más específica" que el contrato de AC-UTIL-009 promete; sólo difiere de Pekko en configuraciones solapadas, donde Pekko depende del hash. Clasificación: representación (diferencia observable sólo en solapamientos). Bloquea: AC-UTIL-009 A7; puede avanzar: el resto de la fila. Propuesta de sustitución por la instrucción del Owner del 2026-11-20: Q-X-21 (paridad observable estricta); esta ficha se conserva por trazabilidad.
- **Filas afectadas:** AC-UTIL-009
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED, alternativa (c). Se ratifica la implementación que reproduce el orden de selección de WildcardIndex de Apache Pekko 2.0.0. Fundamento: aunque el orden de iteración del HashMap de Scala sea accidental, la configuración de despliegue seleccionada constituye comportamiento observable y preservarlo es coherente con Q-X-21. Condiciones: encapsular la compatibilidad con el orden de Scala dentro del mecanismo que la necesita; no extender esta decisión a otras colecciones Rust ni convertirla en una política general de ordenamiento; no presentar este comportamiento como una garantía contractual documentada por Pekko; mantener los casos de paridad existentes; registrar la decisión y actualizar las referencias desactualizadas del inventario y de owner-batch-02.md; conservar la evidencia histórica de los 60.000 conjuntos de fuzz identificándola como histórica, sin repetir esa campaña. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-UTIL-25 — ByteBufferCleaner (liberación explícita de buffers directos)

- **Estado:** aceptada con cambios
- **Evidencia:** actor/src/main/java/org/apache/pekko/io/ByteBufferCleaner.java:17-123 (clase privada del paquete: `clean`, `isSupported`); sin oráculo posible desde fuera del paquete; ByteBufferCleanerSpec.scala:25-34. Consumidores: AC-IO (buffer pools de TCP/UDP), aún sin implementar. En Rust un `Bytes`/`Vec` se libera por `Drop`.
- **Alternativas:** (a) no portar la clase: la liberación determinista de `Drop` cumple el contrato observable (el buffer se libera), `isSupported` sería siempre `true`; requiere que el Owner autorice la exclusión de esta parte de la fila; (b) portar una API `clean`/`is_supported` vacía; (c) esperar a AC-IO.
- **Recomendación:** (a): ninguna API nueva; Q-UTIL-11 no autorizó esta exclusión (sólo 016.7, 016.12, 016.13). AC-UTIL-022 queda `partial` (UnsynchronizedByteArrayInputStream hecho y comparado con el oráculo; falta resolver el cleaner). Clasificación: lenguaje (Drop).
- **Filas afectadas:** AC-UTIL-022
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** «Para ByteBufferCleaner, acepto la no aplicabilidad si se demuestra que el modelo de ownership y liberación de recursos de Rust satisface el propósito del contrato original.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-UTIL-27 — Cierre de las filas de frontera Java/Scala (FutureConverters, OptionConverters/FunctionConverters/JavaDurationConverters, ccompat) eliminadas en 2.0.0

- **Estado:** aceptada
- **Evidencia:** 2.0.0 elimina util/FutureConverters, util/OptionConverters, util/FunctionConverters, util/JavaDurationConverters, util/ccompat y compat/Future (actor/src/main/mima-filters/2.0.x.backwards.excludes: future-converters, javaapi-option, function-converters, java-duration-converters, remove-scala-2.12-support); lo que queda es scala.jdk.* de la biblioteca de Scala (actor/src/main/java/org/apache/pekko/util/OptionalUtil.java:21,38). Único comportamiento propio observable: Timeout.create(java.time.Duration), medido por los casos grabados uc-0537..uc-0549 y TO-NEG-04/05, ya correcto en Rust. Timeout -> java.time.Duration (toJava) lo usan Actor.scala:158, AbstractActor.scala:173, CachePolicy.scala:33 y OptimalSizeExploringResizer.scala:273 (otras unidades).
- **Alternativas:** (a) cerrar 018.1, 018.2 y 018.3 como `done` con el equivalente documentado (un único `Future`, `Option<T>`, closures, `TryFrom<std::time::Duration> for Timeout`) y marcadas `eliminado en 2.0.0`, sin tipo propio; la conversión inversa Timeout -> duración Java se resuelve en las filas consumidoras (JAPI/ACT/DNS/RTG); (b) escribir tipos propios (conversores) y caracterizarlos con el oráculo aunque Pekko 2.0.0 ya no los tenga; (c) excluir alguna fila (requiere autorización explícita).
- **Recomendación:** (a): Q-UTIL-11 (a) y Q-X-4 (A) ya aceptan el equivalente y el Owner marcó ccompat como `eliminado en 2.0.0`; falta confirmar que ello cierra `impl`/`validation` de las tres filas sin conversores propios (las aserciones A1/A2 son pruebas de compilación o delegan en la biblioteca de Scala).
- **Filas afectadas:** AC-UTIL-018.1, AC-UTIL-018.2, AC-UTIL-018.3
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED (a). Registrar los conversores Java/Scala como eliminados en Pekko 2.0.0. No implementarlos. Distinguir explícitamente estos cierres de funcionalidades implementadas y mantener consistente el denominador oficial. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-28)

### Q-UTIL-28 — Cierre de AC-UTIL-009, incluido el uso existente del orden de Scala en Deploy

- **Estado:** aceptada
- **Evidencia:** docs/inventory/actor-classic.tsv (nota de AC-UTIL-009) ; crates/rakka-actor/src/actor/deploy.rs
- **Alternativas:** (a) aceptar el cierre / (b) mantener la fila partial
- **Recomendación:** (a), siempre que estén satisfechos todos los criterios de aceptación
- **Filas afectadas:** AC-UTIL-009
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** AC-UTIL-009: ACCEPTED. Autorizo su cierre en DONE, incluyendo el uso existente del orden de Scala en Deploy, siempre que estén satisfechos todos los criterios de aceptación. Registrada en representación del Owner por su autorización expresa (2026-11-28). (Owner (instrucción en la sesión), 2026-11-27)

### Q-UTIL-29 — Aserciones de ask dentro de AC-UTIL-001

- **Estado:** aceptada
- **Evidencia:** docs/inventory/contracts/classic-foundation.md (AC-UTIL-001 A1, A2)
- **Alternativas:** (a) trasladarlas al contrato de ask / (b) mantenerlas en AC-UTIL-001
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a).
- **Filas afectadas:** AC-UTIL-001
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** Las aserciones de Ask se trasladan a su contrato correspondiente, sin perder trazabilidad. «Autorizo trasladar las aserciones de Ask a su contrato correspondiente. Para CMPA-17 y los comportamientos exclusivamente remotos, identificá primero su contrato responsable. No los elimines del inventario ni de la trazabilidad.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-UTIL-30 — Timeout.create con una java.time.Duration negativa

- **Estado:** aceptada con cambios
- **Evidencia:** docs/evidence/slices/classic-util001-dw010-traceability.md (TO-NEG-CREATE-01..06)
- **Alternativas:** (a) no aplicable: std::time::Duration no tiene signo; los negativos entran por new/of y no se reproducen los rechazos de create / (b) añadir una entrada con signo (segundos i64 y nanos) que reproduzca create / (c) mantener la fila partial
- **Recomendación:** (b) por Q-X-21 (paridad observable); es API pública nueva
- **Filas afectadas:** AC-UTIL-001
- **Unidades afectadas:** UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** Mensaje del Owner del 2026-11-29 (13:40Z): «3. Q-UTIL-30: de acuerdo. La fila queda partial salvo que demuestres las tres condiciones de null con evidencia (prueba o firma de la API), no con argumento. Si std::time::Duration ya descarta el negativo, mostralo.» Contexto: respondía a la propuesta del coordinador «Recomiendo marcarlo no aplicable solo si se demuestran las tres condiciones que fijaste para null, y si no, dejar la fila partial». No autoriza por sí sola cerrar AC-UTIL-001. Registrada en representación del Owner por su instrucción posterior: «Registrá únicamente decisiones previas que puedas verificar contra mis mensajes originales». (Owner (instrucción en la sesión), 2026-11-29)

### Q-X-20 — Veredictos del gate MILESTONE: PASS, INCOMPLETE, FAIL, ERROR y CANCELLED

- **Estado:** aceptada
- **Evidencia:** PR #310 (borrador): el gate de mutantes midió 7 s de build y 132 s de replay por mutante (~7,5 h para 206) y se canceló por costo; el runner con presupuesto (tools/gates/mutant_runner.py) deja resultados parciales. Q-X-14 pide regresión completa de mutantes y fuzzers en cada hito, sin definir qué veredicto produce una corrida parcial, un error del arnés o una cancelación. Hoy el runner sale con 0 (completo y limpio), 1 (mutante sobreviviente o control fallido), 2 (error/parche obsoleto/rechazo) y 3 (pendientes). Los mapas a los veredictos propuestos son 0=PASS, 3=INCOMPLETE, 1=FAIL, 2=ERROR y 143=CANCELLED.
- **Alternativas:** (a) Política propuesta: MILESTONE exhaustivo es PASS únicamente si se completaron todos los controles requeridos (todos los mutantes con resultado fresco DETECTED, control limpio y fuzzers). MILESTONE limitado (presupuesto) es INCOMPLETE mientras queden mutantes pendientes. Un mutante sobreviviente es FAIL, salvo clasificación justificada y revisada. Un error de compilación, del arnés o de parche (incluido un patrón obsoleto) es ERROR, nunca DETECTED. La cancelación es CANCELLED y conserva los checkpoints válidos. (b) Mantener el comportamiento actual: un MILESTONE limitado puede declararse cumplido con la regresión parcial. (c) Exigir siempre la corrida exhaustiva en cada hito sin presupuesto.
- **Recomendación:** (a). Clasificación: política de verificación; no cambia el contrato de Pekko 2.0.0. Consecuencias observables: sólo la clasificación del resultado del gate y qué puede citar un PR de hito como evidencia. Bloquea: declarar cumplida la regresión de mutantes de un hito con una corrida limitada. Puede avanzar: PR de slice con el gate PR.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar (a): política de gates FAST / PR / MILESTONE con presupuestos, checkpoints y reutilización segura de evidencia, y veredictos PASS (sólo con todos los controles requeridos completos) / INCOMPLETE (quedan mutantes pendientes) / FAIL (mutante sobreviviente, salvo clasificación justificada y revisada) / ERROR (fallo de compilación, arnés o parche, incluido un patrón obsoleto; nunca DETECTED) / CANCELLED (cancelación, con los checkpoints válidos conservados). JUSTIFICACIÓN: el MILESTONE completo costaba ~7,5 h (206 mutantes x ~132 s de replay completo sin corte temprano) y se canceló por costo; el runner con fast-kill demostrado contra el oráculo (el build sin mutar coincide con Pekko y la herramienta falla ese caso como divergencia aplicable; si no se puede demostrar, replay completo), presupuesto por defecto (40 mutantes / 30 min), checkpoints reanudables por clave (parche + huella del crate + huella del arnés + configuración + rustc) y reutilización de evidencia sólo para entradas limpias conserva las garantías sin ejecutar el exhaustivo. Ningún gate se desactiva: PR contiene todos los gates por slice vigentes. ALCANCE: (1) autoriza actualizar AGENTS.md con esta política, efectiva una vez integrados #308 y #310; (2) autoriza retirar `mailbox-is-lifo` del conjunto activo únicamente tras demostrar que el patrón está obsoleto y que la propiedad FIFO sigue cubierta (`mailbox-queue-is-lifo`), conservando la trazabilidad histórica; cualquier otro patrón obsoleto sigue siendo ERROR; (3) NO autoriza el MILESTONE exhaustivo (206 mutantes + fuzzers) ni el merge: ambos requieren autorización posterior y explícita. (Owner (instrucción en la sesión), 2026-11-21)

### Q-X-21 — Paridad observable estricta con Apache Pekko 2.0.0: sin divergencias por conveniencia, simplicidad, rendimiento o idioma de Rust

- **Estado:** aceptada
- **Evidencia:** Instrucción del Owner en la sesión del 2026-11-20 (texto literal): "Rakka debe reproducir el comportamiento observable original de Apache Pekko 2.0.0. No autorizo divergencias por conveniencia de implementación, simplicidad, rendimiento o preferencias idiomáticas de Rust. La implementación interna puede ser diferente, pero los resultados observables deben coincidir con Pekko." Cambio de dirección: las propuestas Q-CFG-35 (a), Q-CFG-36 (a) y Q-UTIL-21 (a) (todas `proposed`, ninguna aceptada en owner-decisions.tsv) eligen una divergencia documentada; la propuesta Q-CFG-36 (a) estaba además autorizada como "temporal" en la respuesta del Owner de P10 3/3. Dependencias medidas: Q-UTIL-21 depende del orden de iteración del HashMap inmutable de Scala 2.13 (trie CHAMP: determinista para un conjunto de claves salvo colisiones completas de hash); Q-CFG-36 del orden de un HashSet de Java de SimpleImmutableEntry (hash = hash de la clave XOR hash del valor, tamaño de la tabla, orden de inserción dentro de cada cubeta) y del hashCode de cada ConfigValue de Typesafe Config 1.4.9; Q-CFG-35 del render conciso, del orden de los tags (Set de Scala) y del texto de cada router (P37). Q-X-18 prohíbe leer código de OpenJDK: el comportamiento de HashMap/HashSet se toma del Javadoc y de mediciones del oráculo.
- **Alternativas:** (a) Paridad observable estricta para toda diferencia conocida de P10, sustituyendo Q-CFG-35 (a), Q-CFG-36 (a) y Q-UTIL-21 (a); lo que dependa de módulos aún no implementados (P37, ActorSystem) queda bloqueado y explícito, nunca aceptado. (b) Mantener las propuestas (a) de cada ficha.
- **Recomendación:** (a), por instrucción del Owner. Clasificación: dirección arquitectónica. Bloquea: el cierre de AC-CFG-013, AC-CFG-012.1, AC-CFG-012.2 y AC-UTIL-009 hasta que cada diferencia desaparezca o quede bloqueada por una dependencia. Reversible.
- **Filas afectadas:** AC-CFG-013, AC-CFG-012.1, AC-CFG-012.2, AC-UTIL-009
- **Unidades afectadas:** CFG, UTIL
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED, alternativa (c). La paridad observable estricta se establece como principio transversal de toda la migración de Apache Pekko a Rakka. Replicar la semántica observable contractual, no la implementación interna de Scala o Java. Mantener Rust idiomático. Toda divergencia conocida debe quedar registrada. Las excepciones requieren aprobación explícita del Owner, individualmente. Las dependencias no implementadas permanecen bloqueadas, nunca automáticamente excluidas. No replicar automáticamente defectos de seguridad, abortos de proceso, NPE accidentales ni comportamientos propios de la JVM. Distinguir órdenes contractuales de órdenes accidentales derivados de implementaciones de estructuras de datos. No autoriza otras decisiones, exclusiones ni desviaciones. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-27)

### Q-X-22 — Selección de mutantes y reutilización de evidencia en el nivel PR (enmienda a Q-X-20)

- **Estado:** aceptada con cambios
- **Evidencia:** Diagnóstico de sólo lectura del costo de validación (2026-11-26): un PR como #385 cuesta unos 800-860 s (estimado); 38 mutantes unitarios (385 s, tiempos de la campaña) se seleccionan sólo por la línea `pub mod` de dispatch/mod.rs; un reintento de #383 repitió 43 mutantes ya DETECTED (~470 s); un caso grabado nuevo selecciona por regla todos los mutantes (campaña de 333: 9225 s).
- **Alternativas:** (A) R1 + R2 + R3; (B) R1 a R4; (C) sólo R3; (D) mantener la política vigente. R1: cambio aditivo del corpus; R2: sólo `pub mod`; R3: reutilización por mutante en PR; R4: cobertura sustituye a los tests de integración.
- **Recomendación:** (A). Clasificación: política de verificación; no cambia el contrato de Pekko 2.0.0 ni las garantías de MILESTONE.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar con cambios la opción A (R1, R2 y R3). R1: no disparar una campaña completa por casos independientes añadidos al oráculo; la aditividad textual por sí sola no demuestra independencia semántica: comprobar que los escenarios existentes, sus esperados y su lógica de ejecución no fueron alterados; ejecutar los mutantes nuevos y los afectados; ante incertidumbre, aplicar la selección conservadora vigente. R2: añadir exclusivamente declaraciones `pub mod` no selecciona automáticamente todos los mutantes del módulo padre; analizar los archivos del módulo incorporado y sus efectos sobre código existente; no excluir mutantes afectados por nuevos impls o cambios de comportamiento. R3: reutilizar exclusivamente resultados DETECTED con evidencia vigente; la identidad incorpora las herramientas externas relevantes, incluido rust-anything; nunca reutilizar TIMEOUT, ERROR, SURVIVED ni ejecuciones incompletas. R4 no se acepta por ahora: se mantienen los tests sin instrumentación y la cobertura. Condiciones generales: cobertura mínima del 95 %; cero divergencias no autorizadas; control limpio obligatorio; no se modifican las garantías de MILESTONE; registrar las reglas aplicadas y los mutantes no ejecutados; conservar los logs de las mediciones futuras. Registrada en owner-decisions.tsv en representación del Owner, con su autorización expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-X-23 — Enmienda temporal: mutation testing obligatorio suspendido en el nivel PR

- **Estado:** aceptada
- **Evidencia:** Instrucción del Owner del 2026-11-26. Contexto: para el slice AC-REF-013 (PR #395) la regla vigente selecciona los 341 mutantes (R1 no puede probar scenario.rs); una corrida de los 96 afectados quedó 96/96 DETECTED sobre 3cafa938 y la repetición sobre 3843c563 fue cancelada (12 DETECTED, control CLEAN).
- **Alternativas:** (a) suspender temporalmente la ejecución en PR y reservarla a MILESTONE; (b) mantener Q-X-14 y Q-X-22 en PR.
- **Recomendación:** (a), por instrucción del Owner. Clasificación: política de verificación; no cambia el contrato de Pekko 2.0.0. Temporal y reversible.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** DECISIÓN DEL OWNER, efecto inmediato. Suspendemos temporalmente el mutation testing obligatorio en el nivel PR (enmienda temporal a Q-X-14 y Q-X-22). La ausencia de ejecución de mutantes no bloquea la integración bajo esta excepción explícita del Owner. Los mutantes permanecen en el repositorio; no se elimina código, escenarios, evidencia ni infraestructura. Se mantienen TDD estricto, cargo test, clippy, fmt, deny, cobertura mínima del 95 %, replay de paridad y revisión independiente. Los mutantes nuevos de cada contrato quedan registrados aunque su ejecución se difiera. El mutation testing obligatorio queda reservado al nivel MILESTONE. Se registra la evidencia de mutación pendiente por cada PR. Se suspende toda optimización adicional del sistema de mutantes y la parte de Q-X-22 no integrada. No se inician campañas sin autorización del Owner. Ningún resultado no ejecutado se presenta como exitoso. Registrada en representación del Owner por su instrucción expresa. ACLARACIÓN DEL OWNER (2026-11-26; no amplía la autorización): la suspensión no interfiere con el TDD estricto ni con las pruebas de regresión legítimas. AUTORIZADO: writing tests before implementation; executing tests to observe genuine RED; implementing the minimum change required to achieve GREEN; refactoring while preserving GREEN; reproducing a real defect against its original implementation; temporarily reverting a specific fix in an isolated worktree to verify that a regression test detects the original defect. PROHIBIDO: running the mutation testing framework without explicit Owner authorization; running mutation certification batches; introducing artificial defects into otherwise correct code to evaluate test effectiveness; using manual edits, sed, scripts or other mechanisms to circumvent the mutation testing suspension; manufacturing retrospective RED evidence and presenting it as genuine test-first TDD; disabling or bypassing validation gates. Any temporary regression reproduction must be isolated, documented and fully restored before committing. A legitimate regression reproduction is not a mutation testing campaign. Strict RED/GREEN/REFACTOR remains mandatory. The comprehensive mutation battery is reserved for explicitly authorized certification milestones, particularly Actor Classic completion and Actor Classic + Typed completion. Registrada en representación del Owner por su instrucción expresa. RATIFICACIÓN DEL OWNER (2026-11-27): se ratifica la suspensión de mutation testing. La suspensión incluye mutaciones manuales, eliminación deliberada de código y experimentos equivalentes sobre implementaciones existentes, incluso en copias temporales, worktrees y revisiones independientes; aplica a desarrolladores, revisores y subagentes. TDD estricto continúa siendo obligatorio: RED antes de implementar, GREEN y refactor. La fase RED previa a la implementación no es mutation testing. La revisión estática y la incorporación de nuevos tests funcionales siguen permitidas. Los resultados de los experimentos no autorizados no se usan como evidencia de certificación. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-11-26)

### Q-X-25 — Cierre por dependencias semánticas específicas en todo el inventario Classic

- **Estado:** aceptada
- **Evidencia:** docs/inventory/actor-classic.tsv (columna depends_on) ; Q-CFG-38
- **Alternativas:** (a) cerrar con matriz, evidencia y revisión por contrato / (b) esperar a que cada dependencia esté done
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a).
- **Filas afectadas:** ninguna fila en particular (regla de cierre)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Cierre por dependencias semánticas específicas, generalizado a todo el inventario Classic. «Generalizo este criterio a todo el inventario Classic. Un contrato puede cerrarse aunque una dependencia permanezca partial, siempre que ninguna cláusula pendiente de esa dependencia sea necesaria para satisfacer su comportamiento. Exijo matriz de trazabilidad, evidencia verificable y revisión independiente por cada contrato. No constituye autorización para cierres masivos automáticos.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-X-26 — Contrato responsable de CMPA-17 y de las cláusulas exclusivamente remotas

- **Estado:** aceptada con cambios
- **Evidencia:** docs/inventory/contracts/classic-foundation.md (AC-PATH-002) ; docs/inventory/contracts/classic-cell.md (AC-DW-010, AC-DW-012, AC-CELL-008.1) ; docs/inventory/contracts/classic-system.md (AC-SYS-011)
- **Alternativas:** (a) identificar primero el contrato responsable de cada cláusula, sin eliminarla del inventario ni de la trazabilidad / (b) excluirlas
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a). La identificación está pendiente; la lista de filas no es exhaustiva.
- **Filas afectadas:** AC-PATH-002 ; AC-DW-010 ; AC-DW-012 ; AC-CELL-008.1 ; AC-SYS-011
- **Unidades afectadas:** PATH ; DW ; CELL ; SYS
- **Origen:** classic-foundation
- **Respuesta del Owner:** CMPA-17 y comportamientos exclusivamente remotos: identificar antes su contrato responsable; no se eliminan. «Autorizo trasladar las aserciones de Ask a su contrato correspondiente. Para CMPA-17 y los comportamientos exclusivamente remotos, identificá primero su contrato responsable. No los elimines del inventario ni de la trazabilidad.» Registrada en representación del Owner por su instrucción: «Registrar las decisiones aprobadas en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-X-27 — Ampliación del cierre por dependencias específicas a dependencias pending y partial

- **Estado:** aceptada
- **Evidencia:** docs/inventory/actor-classic.tsv (columna depends_on) ; Q-X-25
- **Alternativas:** (a) aplica también a dependencias pending, con evidencia, matriz y revisión por fila / (b) sólo a dependencias partial
- **Recomendación:** Decidida por el Owner (2026-11-29, owner-decisions.tsv): (a).
- **Filas afectadas:** ninguna fila en particular (regla de cierre)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Ampliación de Q-X-25 a dependencias pending y partial. «Generalizo el criterio a contratos pending y partial de todo el inventario Classic. Una dependencia no necesita estar completamente cerrada si todas las cláusulas requeridas están implementadas y verificadas. Exijo evidencia individual, trazabilidad y revisión independiente. Registrá esta ampliación en owner-decisions.tsv.» Respuesta previa del mismo día (13:40Z): «4. Dependencias pending: sí, el criterio de dependencias específicas también las alcanza.» Registrada en representación del Owner por su instrucción: «Registrá esta ampliación en owner-decisions.tsv». (Owner (instrucción en la sesión), 2026-11-29)

### Q-X-28 — Resolución de las siete filas done con reserva (criterio estricto)

- **Estado:** aceptada con cambios
- **Evidencia:** docs/evidence/type-b-rows.md
- **Alternativas:** (a) partial salvo demostración por fila / (b) mantener done con la reserva anotada
- **Recomendación:** Decidida por el Owner (2026-11-30, owner-decisions.tsv): (a).
- **Filas afectadas:** AC-UTIL-006.5 ; AC-UTIL-013 ; AC-CFG-020 ; AC-PATH-016 ; AC-REF-001.3 ; AC-CELL-005 ; AC-SUP-015
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Criterio estricto para las siete filas con reserva (auditoría 2026-11-30). «Confirmo el criterio estricto de aceptación, sin congelar ni ralentizar la migración funcional hacia los 200 contratos Classic. Sobre las siete filas de tipo B: AC-UTIL-006.5: mantené partial hasta demostrar que Q-UTIL-12 cubre específicamente la diferencia observable de lecturas cortas en streams fragmentados. AC-UTIL-013 y AC-CFG-020: aplicá el criterio de dependencias semánticas previamente autorizado. Si la aserción reasignada pertenece exclusivamente a otro contrato, documentá la evidencia y mantené done. Si es necesaria para satisfacer el contrato original, devolvelo a partial. AC-PATH-016: partial hasta resolver la divergencia de selección con #uid. Q-REF-8 permanece abierta. AC-REF-001.3: partial hasta verificar el alcance exacto de Q-REF-6. No amplíes implícitamente una decisión del Owner. AC-CELL-005: no exijo reproducir literalmente el texto de NullPointerException de la JVM si es un detalle específico de plataforma sin relevancia contractual. Exijo preservar el comportamiento observable. Para los dos bordes implementados antes de sus pruebas, demostrá la capacidad de detección de las pruebas mediante una regresión controlada. No declares retroactivamente que hubo TDD. AC-SUP-015: partial hasta demostrar que el camino del ejecutor está efectivamente cubierto o que no pertenece a este contrato. Registrá estas decisiones y corregí el inventario mediante un PR acotado.» Registrada en representación del Owner por su instrucción. (Owner (instrucción en la sesión), 2026-11-30)

### Q-X-29 — Registro de contratos eliminados en Pekko 2.0.0

- **Estado:** aceptada con cambios
- **Evidencia:** docs/inventory/actor-classic.tsv (impl)
- **Alternativas:** (a) registrarlos como removed_upstream, previa verificación individual y sin contar como migrados; el denominador no cambia sin decisión del Owner / (b) no distinguirlos
- **Recomendación:** Decidida por el Owner (2026-11-30, owner-decisions.tsv): (a).
- **Filas afectadas:** ninguna fila en particular (regla de registro)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Código eliminado en Pekko 2.0.0: se registra como removed_upstream. «Autorizo registrar el código eliminado de Pekko 2.0.0 como removed_upstream, previa verificación individual. No lo contabilices como funcionalidad migrada ni modifiques unilateralmente el denominador oficial.» Registrada en representación del Owner por su instrucción. (Owner (instrucción en la sesión), 2026-11-30)

### Q-X-30 — Separación entre comportamiento productivo e infraestructura de pruebas (Warning de TestEventListener)

- **Estado:** aceptada con cambios
- **Evidencia:** docs/inventory/contracts/ (AC-CELL-004, AC-SYS-003.1, AC-TK-005.3)
- **Alternativas:** (a) separar lo que produce sólo la infraestructura de pruebas, con separación demostrable, verificación por fila y la obligación conservada en TestKit (el Warning de TestEventListener va a AC-TK-005.3) / (b) exigirlo en la fila productiva
- **Recomendación:** Decidida por el Owner (2026-11-30, owner-decisions.tsv): (a).
- **Filas afectadas:** AC-CELL-004 ; AC-SYS-003.1 ; AC-TK-005.3
- **Unidades afectadas:** CELL ; SYS ; TK
- **Origen:** classic-foundation
- **Respuesta del Owner:** Separación entre comportamiento productivo e infraestructura de pruebas (Warning de TestEventListener). «Autorizo la reasignación de la línea Warning generada específicamente por TestEventListener a AC-TK-005.3. Aplicá el criterio de separación de responsabilidades semánticas: Verificá contra el código Scala de Pekko 2.0.0 que el Warning es responsabilidad exclusiva de TestEventListener. Demostrá que AC-CELL-004 y AC-SYS-003.1 satisfacen todas sus restantes cláusulas aplicables. Conservá la evidencia original y la trazabilidad hacia AC-TK-005.3. No elimines la obligación de verificar ese comportamiento cuando migremos TestKit. No excluyas los Warning producidos por el runtime de Actor Classic. Registrá la decisión en owner-decisions.tsv. Si ambas filas satisfacen estos criterios, autorizo su cierre. Generalizo este criterio a otros casos equivalentes donde exista una separación demostrable entre el comportamiento productivo y la infraestructura de pruebas.» «No detengas el desarrollo ni esperes nuevas confirmaciones para casos equivalentes que cumplan estrictamente este criterio.» Registrada en representación del Owner por su instrucción. (Owner (instrucción en la sesión), 2026-11-30)

### Q-X-31 — Mutation testing incremental de SimLab: sustituye el catálogo, las campañas y la suspensión Q-X-23

- **Estado:** aceptada con cambios
- **Evidencia:** Instrucción del Owner del 2026-12-07 (contrato de sustitución del mutation testing). Referencia: getsyntegrity/simLab 71edae3, scripts/mutate y skills/incremental-mutation-testing.
- **Alternativas:** (a) campañas dirigidas y temporales con scripts/mutate, elegidas por el revisor, con 600 s totales por PR; (b) mantener el catálogo, el runner presupuestado y la certificación exhaustiva.
- **Recomendación:** (a), por instrucción del Owner. Sustituye la parte de mutantes de Q-X-14, los niveles de Q-X-20 que ejecutan mutantes, Q-X-22 y Q-X-23. No cambia el contrato de Pekko 2.0.0.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Aceptada respecto de la sustitución de la infraestructura de mutantes anterior y de la metodología incremental. Quedan explícitamente pendientes las garantías de aislamiento y de presupuesto que aún no están implementadas: esta aceptación no las afirma. (Owner (instrucción en la sesión), 2026-12-08)

### Q-X-32 — Presupuesto de mutation testing incremental y excepción puntual del 2026-12-08

- **Estado:** aceptada
- **Evidencia:** Instrucción del Owner del 2026-12-08. Candidato 047cbb536d88753acc2c3037999465ac5ded8b7d: gate PR 409 s (supera el máximo de 300 s: defecto) y campaña incremental 139 s = 548/600 s, PASS 5/5 KILLED (overlap-unordered, overlap-drops-last, overlap-serial, size-zero-rejected, size-minus-one-accepted), record_sha256 12baa1832c081da3217b666e9fed97d2d1e9fb23a0c598182cf936e6866363a2. Campaña extraordinaria de aceptación del ejecutor: 177 s, sigue INCOMPLETE. Acumulado real: 725 s.
- **Alternativas:** (a) certificación incremental, reintentos, campañas extraordinarias (con autorización y presupuesto propios fijados antes) y evidencia histórica son cosas distintas, sin reclasificación retroactiva para obtener PASS; (b) una sola bolsa de 600 s para todo lo ejecutado sobre un candidato.
- **Recomendación:** (a), por instrucción del Owner. Excepción única, sólo para 047cbb536d88753acc2c3037999465ac5ded8b7d: los 177 s de la campaña extraordinaria no se cargan a la certificación incremental; no es automática ni reutilizable y no cambia ningún límite. scripts/mutate acumula los reintentos y separa las campañas extraordinarias por SHA y directorio de estado local; no verifica la autorización (una referencia nueva obtiene presupuesto nuevo), otro XDG_STATE_HOME reinicia la cuenta y no tiene lock.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Aceptada la política de certificación incremental y campañas extraordinarias. La excepción de 047cbb536d88753acc2c3037999465ac5ded8b7d es excepcional, histórica, ya consumida y no reutilizable. Se mantienen: gate PR máximo 300 s, certificación completa máximo 600 s, cobertura mínima 95 %. (Owner (instrucción en la sesión), 2026-12-08)

### Q-X-33 — Presupuesto de certificación del gate de PR: objetivo 300 s, operativo 600 s, máximo absoluto 900 s

- **Estado:** aceptada
- **Evidencia:** Instrucción del Owner del 2026-12-09 (certificada en #711, gate externo 413 s APPROVED sobre 5269b1c62cfd; evidencia en rakka-evidence-archive/2026-12-09-pr711-cert). Gate PR: hasta 300 s objetivo de optimización; de 301 a 600 s aceptable si todo pasa; de 601 a 900 s BLOCKED salvo excepción explícita y registrada del Owner; más de 900 s BLOCKED siempre; gate más campaña de mutantes, 900 s combinados; agotar el presupuesto antes de completar los controles obligatorios es BLOCKED. Implementado en tools/certify/gate_pr.py (PR_TARGET_SECONDS, PR_OPERATIVE_SECONDS, PR_ABSOLUTE_SECONDS) y scripts/mutate (LIMIT=900).
- **Alternativas:** (a) tres niveles 300/600/900 s con 900 s combinados gate más campaña; (b) mantener «gate PR máximo 300 s, certificación completa máximo 600 s» de la Q-X-32 aceptada
- **Recomendación:** (a), por instrucción del Owner. Sustituye de Q-X-32 sólo la cifra de 600 s de la certificación incremental y el máximo de 300 s del gate PR; el resto de Q-X-31 y Q-X-32 (excepción de 047cbb53 consumida, campañas extraordinarias, reintentos) no cambia.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Aceptada la política 300/600/900 del gate PR (objetivo de optimización 300 s, presupuesto operativo 600 s, máximo absoluto 900 s; de 601 a 900 s BLOCKED salvo excepción explícita del Owner; más de 900 s BLOCKED) con 900 s combinados de gate más campaña de mutantes. Sustituye los límites temporales anteriores de Q-X-31 y Q-X-32 (gate PR máximo 300 s, certificación completa máximo 600 s) donde exista contradicción; su historial y las demás decisiones aceptadas se conservan. (Owner (instrucción en la sesión), 2026-12-09)

### Q-X-34 — Reescribir la historia de una rama no recupera presupuesto de mutantes: restricción procedimental, no técnica

- **Estado:** aceptada
- **Evidencia:** Instrucción del Owner del 2026-12-09 (cierre de #708, 3ca0b0a5). scripts/mutate cobra a una campaña incremental todos los commits BASE..CAND por SHA, desde los registros del directorio de estado. Un rebase o amend da SHA nuevos, así que los registros ya hechos dejan de encontrarse y el consumo previo queda excluido. No hay persistencia, identidad de rama ni de árbol que lo impida.
- **Alternativas:** (a) documentar el comportamiento ante historia reescrita y prohibirlo por política de la Factory, sin mecanismo nuevo; (b) añadir persistencia, identidad de rama o de árbol para que el consumo sobreviva a la reescritura
- **Recomendación:** (a), por instrucción del Owner (opción 1). Reescribir la historia para recuperar presupuesto está prohibido por la política operativa de la Factory; es una restricción procedimental, no una frontera de seguridad técnicamente impuesta. No se autoriza ningún mecanismo de persistencia, identidad de rama ni de árbol. No cambia el presupuesto de Q-X-33.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Opción 1, autorizada explícitamente por el Owner el 2026-12-09 (evidencia literal: rakka-evidence-archive/2026-12-09-q-x-34-owner-authorization.md). 1) El presupuesto incremental de mutantes es acumulativo entre commits de una misma rama. 2) No se permite recuperar presupuesto consumido mediante rebase, amend, reset ni otra reescritura del historial. 3) Es una restricción procedimental de la Software Factory, no una garantía implementada automáticamente por scripts/mutate. 4) Los presupuestos extraordinarios permanecen asociados al candidato. 5) El Owner acepta el riesgo residual de que la reescritura del historial pueda excluir consumo previamente registrado. 6) No se autoriza infraestructura adicional (persistencia, identidad de rama ni de árbol) ni modificaciones de lógica para resolver ese riesgo en este PR. (Owner (instrucción en la sesión), 2026-12-09)

### Q-X-35 — Charter estratégico de Rakka (STR-001)

- **Estado:** aceptada
- **Evidencia:** Issue #746; PR #747, candidato 8ae9d2bb80d1ba6a64ff0b48eaea52b675d82d02 (docs/en|es/vision/vision.md, docs/en|es/architecture/principles.md); ratificación del Owner del 2026-12-16
- **Alternativas:** (a) ratificar el North Star: Rakka es una plataforma de ejecución distribuida nativa de Rust para aplicaciones, workflows durables y agentes; el objetivo inmediato es habilitar el desarrollo de Syntegrity; la migración de Pekko sigue en alcance / (b) mantener sólo el port de los módulos de actores descrito en AGENTS.md
- **Recomendación:** (a). Principios: Pekko First (Q-X-11); Rust Native; Syntegrity First como prioridad de entrega; Evidence Driven; Tokio como candidato de infraestructura async sujeto a ADX-001; Temporal como referencia arquitectónica de ejecución durable; Agentic Native como evolución de plataforma; documentación EN/ES equivalente; Archify es una herramienta documental, no un proyecto independiente. La redacción de AGENTS.md la aplica el Owner (archivo reservado).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). Principios: «Pekko First. Rust Native. Syntegrity First como prioridad de entrega. Tokio como candidato de infraestructura async sujeto a ADX-001. Temporal como referencia arquitectónica de ejecución durable. Agentic Native como evolución de plataforma. Mantener documentación EN/ES equivalente. Archify es una herramienta documental, no un proyecto independiente.» Precisión del Owner tras la revisión de f70217a6 (2026-12-16): «7. m6: incorporar explícitamente Evidence Driven entre los principios estratégicos.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-36 — Hitos M0, M0.1, M1, M2, M3 y M4; los hitos de docs/platform-ready.md pasan a históricos

- **Estado:** aceptada
- **Evidencia:** docs/platform-ready.md (D-PR-1 y tabla de hitos); docs/en|es/vision/vision.md del candidato 8ae9d2bb
- **Alternativas:** (a) adoptar M0 Certified Baseline, M0.1 Strategic Architecture & Planning, M1 Syntegrity Development Ready, M2 Syntegrity Production Ready, M3 Pekko Migration Complete y M4 Rakka Distributed Execution Platform; los hitos ratificados M0 a M5 se citan como PR-M0 a PR-M5 y, con DEV-W, DEV-CQRS, PROD-1, SCALE y TYPED, quedan como históricos / (b) conservar los hitos de docs/platform-ready.md
- **Recomendación:** (a). Sustituye D-PR-1 y la tabla de hitos de docs/platform-ready.md, cuyo texto se conserva literal. Rige el criterio de cierre de hito de docs/platform-ready.md. M3 y M4 no son necesariamente secuenciales. Definiciones y correspondencia: docs/platform-ready.md, sección Sustitución (STR-001, 2026-12-16).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-37 — Orden por cierre transitivo de dependencias de Syntegrity; Typed obligatorio en M1

- **Estado:** aceptada con cambios
- **Evidencia:** D-PR-3; Q-X-13 (docs/unit-plan.md, olas 0 a 9); Q-X-8; ROADMAP Platform Ready revisión 1, sección 4 (rakka-pending-2026-12-15/platform-ready)
- **Alternativas:** (a) sustituir el orden Classic primero por el cierre transitivo de las dependencias que Syntegrity necesita / (b) mantener D-PR-3
- **Recomendación:** (a), con precisiones del Owner: Typed es obligatorio en M1 y es la API principal para Syntegrity; Classic proporciona el kernel necesario según Q-X-8; no se requiere completar Classic antes de comenzar Typed. R son las capacidades observables de Pekko que usa Syntegrity, ratificadas en M0.1; C(R) es el cierre de depends_on sobre los inventarios, podado por cláusula según Q-X-25 y Q-X-27 sólo en el inventario Classic, su alcance original: extender la poda a Typed u otros módulos requiere evidencia y autorización del Owner; el trabajo sigue el orden topológico de C(R). Cada fila de C(R) conserva la semántica de Pekko 2.0.0 (Q-X-11), sin API temporal ni divergencia sin decisión del Owner. Las filas fuera de C(R) no se excluyen. C(R) se calcula de forma determinista fuera de las sesiones IA y lo verifica un revisor independiente; STR-005 determina el mecanismo mínimo reutilizando herramientas existentes, sin prescribir un script nuevo (Q-X-46). Sustituye D-PR-3; modifica Q-X-13: las unidades y filas de docs/unit-plan.md siguen valiendo y el orden de sus olas deja de ser normativo.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a) con precisiones. STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «Typed es obligatorio en M1 y constituye la API principal para Syntegrity. Classic proporciona el kernel necesario, según Q-X-8. Se sustituye el orden Classic-first por el cierre transitivo de dependencias. No se requiere completar Classic antes de comenzar Typed.» Precisión del Owner tras la revisión de f70217a6 (2026-12-16): «2. m1: Q-X-25 y Q-X-27 mantienen su alcance original. No extender automáticamente la poda de contratos a Typed ni a otros módulos. Cualquier extensión requiere evidencia y autorización Owner. 3. m2: Q-X-37 exige calcular y verificar el cierre transitivo, pero no prescribe crear un script nuevo. STR-005 determinará el mecanismo mínimo reutilizando herramientas existentes. Q-X-46 sigue vigente.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-38 — Alcance de M3: todos los módulos de Apache Pekko 2.0.0

- **Estado:** aceptada con cambios
- **Evidencia:** Q-X-10; D-PR-2; D-PR-11; D-PR-12; Q-X-29
- **Alternativas:** (a) M3 = docs/inventory/actor-classic.tsv y actor-typed.tsv al 100 % más los módulos admitidos por decisión / (b) todos los módulos de Apache Pekko 2.0.0
- **Recomendación:** Recomendación del análisis de STR-001: (a). Elección del Owner: (b), con precisiones: todos los módulos de Apache Pekko 2.0.0 forman parte del alcance de evaluación y migración de M3; cada módulo debe inventariarse; las adaptaciones, sustituciones y exclusiones requieren evidencia y autorización del Owner; no se exige reproducir mecanismos específicos de la JVM cuando exista una adaptación Rust autorizada. Amplía Q-X-10. Las filas eliminadas en 2.0.0 siguen Q-X-29.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se elige (b), no la recomendación (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «Todos los módulos de Apache Pekko 2.0.0 forman parte del alcance de evaluación y migración de M3. Cada módulo debe inventariarse. Las adaptaciones, sustituciones y exclusiones requieren evidencia y autorización del Owner. No se exige reproducir mecanismos específicos de JVM cuando exista una adaptación Rust autorizada.» Precisión del Owner tras la revisión de f70217a6 (2026-12-16): «1. M1: corregir el parche Owner de AGENTS.md para que el inventario Classic + Typed deje de representar el 100% de M3. Todos los módulos de Apache Pekko 2.0.0 deben evaluarse e inventariarse. No autorizar exclusiones implícitas.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-39 — Distribución en M2 sólo si la producción de Syntegrity la exige

- **Estado:** aceptada
- **Evidencia:** D-PR-6; ADR-0009 de Syntegrity (Proposed)
- **Alternativas:** (a) modificar D-PR-6: Remote, Cluster, Sharding, IO y FSM entran en M2 sólo si el requisito de producción ratificado de Syntegrity lo exige; si no, quedan en M3 (Q-X-38) o M4 / (b) mantener SCALE como hito diferido
- **Recomendación:** (a). Modifica D-PR-6; SCALE pasa a histórico (Q-X-36).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-40 — Referencias de D-PR-4 y D-PR-15 a los hitos vigentes

- **Estado:** aceptada
- **Evidencia:** D-PR-4; D-PR-15; nota de AC-SCH-009
- **Alternativas:** (a) la cadena suspendida del scheduler (S-C2-B, S-C2-B2, S-C3, S-B1/AC-DSP-001, AC-SCH-015) entra en el hito en cuyo cierre aparezca (M1 o M2), y si no en M3; hasta entonces sigue suspendida y AC-SCH-009 sigue partial; la autorización por oleadas de D-PR-15 se aplica a las oleadas del nuevo M1 y cada merge sigue exigiendo PR y SHA autorizados / (b) mantener las referencias a PR-M5
- **Recomendación:** (a). D-PR-4 y D-PR-15 siguen vigentes con estas referencias.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-41 — M0 Certified Baseline

- **Estado:** aceptada con cambios
- **Evidencia:** docs/platform-ready.md (PR-M0 cumplido en 319ed2c1); Q-X-20 (reutilización de evidencia por SHA)
- **Alternativas:** (a) M0 = un SHA de feat/pekko-rust-pilot-migration elegido por el Owner, certificado con el gate PR externo y con la evidencia local conciliada / (b) tomar PR-M0 como línea base
- **Recomendación:** (a), con precisiones del Owner: se reutilizan las certificaciones existentes cuando corresponden al SHA y al árbol exactos y satisfacen la política vigente; no se repiten certificaciones innecesariamente. La coincidencia de árbol por sí sola nunca reutiliza una certificación: la certificación pertenece a la identidad de su SHA (un SHA nuevo necesita la suya aunque su árbol coincida) y la evidencia sólo se reutiliza según las reglas autorizadas por la política vigente (Q-X-20). PR-M0 (319ed2c1) queda como historial.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a) con precisiones. STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «Reutilizar certificaciones existentes cuando correspondan al SHA y árbol exactos y satisfagan la política vigente. No repetir certificaciones innecesariamente.» Precisión del Owner al autorizar la certificación externa de S0 (2026-12-16): «No reutilizar automáticamente una certificación por coincidencia de árbol. Respetar la identidad y las reglas de reutilización autorizadas por la política vigente.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-42 — M0.1 Strategic Architecture & Planning: STR-001 a STR-006

- **Estado:** aceptada con cambios
- **Evidencia:** Issue #746; docs/en|es/architecture/principles.md del candidato 8ae9d2bb (tabla STR-002 a STR-006)
- **Alternativas:** (a) M0.1 comprende STR-001 (charter y arquitectura documental), STR-002 (ADX de Tokio: executor y propiedad del runtime), STR-003 (arquitectura objetivo y adaptación JVM/Rust por módulo), STR-004 (límites de durabilidad), STR-005 (camino crítico: C(R) de M1 y umbrales de aceptación de producción) y STR-006 (reconciliación del backlog); cada uno se abre con autorización del Owner / (b) planificar sin M0.1
- **Recomendación:** (a), con precisiones del Owner: los diagramas adicionales de secuencia, despliegue y evolución se transfieren explícitamente a STR-003; los criterios de aceptación de STR-001 se actualizan para reflejarlo sin perder trazabilidad (docs/owner-batch-02.md, sección STR-001 S0). D-PR-5 y R se resuelven antes de calcular C(R).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a) con precisiones. STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «M0.1 comprende STR-001 a STR-006. Los diagramas adicionales de secuencia, despliegue y evolución se transfieren explícitamente a STR-003. Actualizar los criterios de aceptación de STR-001 para reflejar esa transferencia, sin perder trazabilidad.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-43 — División del PR #747 en PR de hasta 400 líneas

- **Estado:** aceptada con cambios
- **Evidencia:** PR #747, candidato 8ae9d2bb80d1ba6a64ff0b48eaea52b675d82d02 (1175 líneas, 18 archivos), rama docs/str-001-strategic-charter
- **Alternativas:** (a) S0 y cuatro PR (validador; Archify y ARC-001; ARC-002; documentos del charter), ramas chore/str-001-* desde origin/feat/pekko-rust-pilot-migration / (b) revisar #747 completo
- **Recomendación:** (a), con precisiones del Owner: se preservan el candidato 8ae9d2bb y su rama; cada candidato intermedio es autónomo y certificable; se corrige toda dependencia circular entre validador, documentos, modelos y fixtures; ningún PR intermedio puede fallar por ausencia de entregables de slices posteriores. El validador admite inicialización parcial en los slices intermedios; la validación final de STR-001 usa el modo estricto, que exige ambos árboles documentales (docs/en y docs/es) y los modelos obligatorios (arc-001.json y arc-002.json en EN y ES), y eliminar ambos árboles nunca da PASS en modo estricto. Los tests negativos se registran para PR-1 y se implementan allí. El plan corregido está en docs/owner-batch-02.md, sección STR-001 S0. El PR #747 queda abierto como referencia hasta integrar los cuatro PR y lo cierra el Owner.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a) con precisiones. STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «Preservar el candidato 8ae9d2bb y su rama. Dividir #747 según el plan propuesto, con máximo 400 líneas por PR. Verificar que cada candidato intermedio sea autónomo y certificable. Corregir cualquier dependencia circular entre el validador, los documentos, los modelos y sus fixtures. No permitir PRs intermedios que fallen por ausencia de entregables de slices posteriores.» Precisión del Owner al autorizar la certificación externa de S0 (2026-12-16): «El validador puede admitir inicialización parcial durante los slices intermedios. La validación final de STR-001 debe exigir la existencia de ambos árboles documentales y los modelos obligatorios. Eliminar ambos árboles no puede producir PASS en modo estricto. Registrar los tests negativos correspondientes para PR-1, sin implementarlos todavía.» Tests negativos N-1 a N-9 en docs/owner-batch-02.md, sección STR-001 S0. Precisión del Owner tras la revisión de f70217a6 (2026-12-16): «9. o2: la validación estricta final debe exigir los cuatro pares documentales obligatorios — vision, principles, documentation y migration — y los modelos ARC-001 y ARC-002 en ambos idiomas. Registrar el criterio y los tests negativos para PR-1. No implementarlos ahora. 10. o3: mantener el límite de 400 líneas sin excepciones.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-44 — Incumplimiento: ejecución determinista dentro de una sesión IA en STR-001

- **Estado:** aceptada
- **Evidencia:** PR #747 (sección Evidence: in-session feedback, not certification); política del Owner del 2026-12-08 (toda ejecución determinista fuera de las sesiones IA, sin excepción para TDD)
- **Alternativas:** (a) registrar el incumplimiento; los resultados obtenidos en sesión son feedback sin valor de certificación; RED, GREEN, gates y certificación se ejecutan fuera de las sesiones IA sobre los SHA de los PR derivados / (b) aceptar la evidencia en sesión
- **Recomendación:** (a). Registro y recertificación externa en docs/owner-batch-02.md, sección STR-001 S0.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «Registrar el incumplimiento de ejecución determinista dentro de sesión. RED, GREEN, gates y certificación fuera de las sesiones IA.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-45 — Sin ampliación de la infraestructura de gates en STR-001

- **Estado:** aceptada
- **Evidencia:** tools/gates; Q-X-20
- **Alternativas:** (a) tools/architecture/check_bilingual.py no se conecta a ningún gate en STR-001; conectarlo es una tarea aparte que autoriza el Owner / (b) conectarlo en STR-001
- **Recomendación:** (a), con precisión del Owner: no se amplía la infraestructura de gates en STR-001.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). STR-001, ratificación del Owner del 2026-12-16 (texto literal también en docs/owner-batch-02.md, sección STR-001 S0). «No ampliar infraestructura de gates en STR-001.» Precisión del Owner (2026-12-16): «Q-X-45 prohíbe agregar gates, niveles, runners o infraestructura nueva, y ejecutar check_bilingual.py contra la documentación dentro de un gate. No prohíbe registrar tools/architecture/tests en la tupla SUITES de tools/gates/python_tests.py, el gate python-tests existente, para conservar el invariante de completitud de suites (test_every_test_file_of_the_suites_runs). Sin exclusiones.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-46 — Minimalismo operativo (Operational Minimalism)

- **Estado:** aceptada con cambios
- **Evidencia:** Directiva del Owner del 2026-12-16; herramientas nuevas de STR-001 (candidato 8ae9d2bb80d1ba6a64ff0b48eaea52b675d82d02: tools/architecture/check_bilingual.py, generate.py, archify.lock.json, tests/) y rakka-pending-2026-12-16/str-001-s0/certify-s0.sh; tools/certify/gate_pr.py; tools/gates; Q-X-44; Q-X-45; política del Owner del 2026-12-08
- **Alternativas:** (a) adoptar los principios de la directiva y aplicarlos a las herramientas nuevas de STR-001 según docs/owner-batch-02.md, sección Q-X-46: se conserva sólo check_bilingual.py y sus tests como excepción Python autorizada, que no es precedente, limitada a equivalencia estructural EN/ES e integridad documental sin cobertura equivalente demostrada; generate.py, test_generate.py y certify-s0.sh se eliminan del plan y archify.lock.json se sustituye por archify.sha256; se usan el CLI de Archify, gh, shasum, unzip, node, git y tools/certify/gate_pr.py; SHA256SUMS se conserva e incluye COMMANDS.md / (b) adoptar los principios sin modificar el plan de STR-001
- **Recomendación:** (a). Principios: minimizar la superficie operativa y de mantenimiento; eliminar duplicación, no garantías; no proliferar scripts auxiliares Python, Shell o JavaScript; reutilizar herramientas, comandos y mecanismos de certificación existentes; preferir CLI oficiales frente a wrappers propios; toda herramienta operativa nueva se justifica y la autoriza el Owner; preferencia por Rust para herramientas propias permanentes justificadas, sin contradecir las excepciones que autoriza Q-X-46; sin migrar las herramientas existentes; sin xtask ni crates de tooling en esta etapa; ejecución determinista fuera de las sesiones IA.
- **Filas afectadas:** ninguna fila del inventario (operación y herramientas)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica Q-X-46 y la propuesta de simplificación, con precisiones. Texto del Owner (copia literal): «1. Autorizo excepcionalmente check_bilingual.py y sus tests como única herramienta permanente nueva de STR-001. Esta autorización no constituye precedente para incorporar otros scripts Python. 2. Eliminar del plan de los PRs derivados: generate.py de tools/architecture; test_generate.py; archify.lock.json, sustituido por archify.sha256; certify-s0.sh. 3. Conservar SHA256SUMS para verificar la integridad de los parches Owner. No requiere ningún script adicional. 4. Utilizar directamente Archify CLI y el certificador existente tools/certify/gate_pr.py. 5. Las validaciones propias de Archify no deben duplicarse en check_bilingual.py cuando exista evidencia externa de que el CLI las cubre. Mantener únicamente las comprobaciones adicionales necesarias para la equivalencia estructural EN/ES. 6. Conservar la validación estricta final y los tests negativos N-1 a N-5. 7. Mantener la verificación de versión, procedencia, licencia, integridad del artefacto y reproducibilidad de Archify.» Precisión del Owner tras la revisión de f70217a6 (2026-12-16): «4. m3: corregir los comandos Archify para garantizar: - Detención ante cualquier fallo. - Ninguna ejecución de artefactos cuya integridad no haya sido verificada. - Ausencia de reutilización accidental de extracciones anteriores. - Propagación correcta de errores. - Orden determinista de hashes. 6. m5: Operational Minimalism elimina duplicación, no garantías. Mantener las comprobaciones de enlaces, decisiones conocidas e identificadores documentales cuando no exista cobertura equivalente demostrada mediante herramientas existentes. No crear otro validador. 8. o1: incorporar Operational Minimalism a AGENTS.md mediante el parche reservado al Owner. 11. o4: incluir COMMANDS.md en SHA256SUMS. Evitar nuevas dependencias operativas innecesarias.» Precisión del Owner al autorizar la implementación de la remediación (2026-12-16): «Mantener la preferencia por Rust para herramientas permanentes, sin convertirla en una obligación absoluta que contradiga las excepciones autorizadas por Q-X-46.» (Owner (instrucción en la sesión), 2026-12-16)

### Q-X-47 — Arquitectura de ejecución conectable (STR-002)

- **Estado:** aceptada
- **Evidencia:** Issue #753; docs/en|es/architecture/execution.md; crates/rakka-actor/src/dispatch/dispatcher.rs:20 (Executor, privado del crate)
- **Alternativas:** (a) Rakka conserva la semántica de ejecución de actores y los executors intercambiables aportan el mecanismo / (b) ligar el runtime de actores a un único executor o runtime
- **Recomendación:** (a). El executor nativo es la implementación inicial; dispatchers distintos pueden usar executors distintos; selección por configuración o inyección al construir, sin reemplazo en caliente; reutilizar las interfaces existentes; Pekko First y Q-X-8; un executor nuevo demuestra equivalencia semántica antes de adoptarse; Tokio, la propiedad del runtime async y el rendimiento esperan evidencia (ADX-001); M1 no depende de un segundo executor. No autoriza cambios de runtime.
- **Filas afectadas:** ninguna fila del inventario (arquitectura de ejecución)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). Rakka conserva la semántica de ejecución de actores; los executors intercambiables aportan el mecanismo. Se mantiene el executor nativo; Tokio u otros podrán incorporarse después sin cambiar los contratos de actor de los consumidores ni bloquear M1. Selección por configuración o inyección al construir; sin reemplazo en caliente. Ver issue #753. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-48 — Carpeta de los registros de ingeniería activos

- **Estado:** aceptada
- **Evidencia:** DOC-000.S0 (D1); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) engineering/ / (b) dentro de odd/ / (c) quedan en docs/
- **Recomendación:** (a). docs/ queda sólo para documentación humana EN/ES; odd/ sigue como seguimiento por tarea; docsold/ conserva lo histórico.
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED — engineering/ for active engineering records. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-49 — Organización interna de engineering/

- **Estado:** aceptada con cambios
- **Evidencia:** DOC-000.S0 (D2); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) conservar las rutas relativas / (b) reorganizar durante el traslado
- **Recomendación:** (a), como estrategia de migración; no aprueba de forma permanente la organización actual.
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED WITH CONSTRAINT — preserve relative paths during relocation. This is a migration strategy, not a permanent endorsement of the current internal organization. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-50 — Ubicación de los registros legales y de sala limpia

- **Estado:** aceptada
- **Evidencia:** DOC-000.S0 (D3); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) engineering/legal/ / (b) excepción permanente en docs/legal/
- **Recomendación:** (a), conservando contenido y procedencia, con la validación de sala limpia igual de estricta.
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED — engineering/legal/, preserving content, provenance and strict cleanroom validation. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-51 — Destino de platform-ready

- **Estado:** aceptada con cambios
- **Evidencia:** DOC-000.S0 (D4); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) documentación oficial bilingüe / (b) registro en engineering/
- **Recomendación:** (a), conciliando lo sustituido por STR-001 sin restaurar decisiones obsoletas.
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED — platform-ready documentation belongs in the official bilingual documentation. Reconcile superseded content with accepted STR-001 decisions; do not silently restore obsolete decisions. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-52 — Excepción al límite de 400 líneas para el núcleo del paquete (S7)

- **Estado:** rechazada
- **Evidencia:** DOC-000.S0 (D5); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) excepción para sustituir rutas y regenerar / (b) slices incrementales dentro del límite
- **Recomendación:** (a) excepción atómica.
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** NOT APPROVED — no exception to the 400-line limit at this stage. Analyze incremental alternatives for S7. Distinguish pure renames, mechanical reference updates, deterministic generated output and tooling modifications. If an atomic exception is unavoidable, return evidence and request separate Owner authorization. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-53 — Destino de la evidencia del piloto

- **Estado:** aceptada
- **Evidencia:** DOC-000.S0 (D6); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) engineering/evidence/pilot/ / (b) docsold/
- **Recomendación:** (a), conservando la evidencia y actualizando AGENTS.md por el proceso que controla el Owner.
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED — engineering/evidence/pilot/, preserving evidence and updating AGENTS.md through the existing Owner-controlled process. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-54 — Registro formal de estas decisiones

- **Estado:** aceptada
- **Evidencia:** DOC-000.S0 (D7); odd/tasks/doc-000-s0-inventory.md
- **Alternativas:** (a) registrarlas con el mecanismo de decisiones / (b) dejarlas sólo en el plan
- **Recomendación:** (a).
- **Filas afectadas:** ninguna fila del inventario (documentación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** ACCEPTED — record the decisions through the existing formal decision mechanism. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-55 — Certificación integral posterior al merge: cuándo puede omitirse

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-17 (texto literal en docs/owner-batch-02.md, sección Q-X-55 y Q-X-56); Q-X-41; Q-X-20
- **Alternativas:** (a) omitirla exclusivamente cuando se cumplen todas las condiciones enumeradas y exigirla en cualquier otro caso / (b) exigirla siempre tras cada merge
- **Recomendación:** (a), por instrucción del Owner. Condiciones: certificación integral pre-merge APPROVED; revisión independiente aprobada; candidato autorizado y base certificada sin cambios; árbol integrado y submódulos idénticos a los certificados; identidad del commit integrado y de sus padres verificada contra el método de merge; HEAD remoto y trazabilidad de evidencias verificados; controles dependientes del SHA, del historial o del entorno satisfechos; sin incidente de reproducibilidad relevante sin resolver que invalide la equivalencia. Si el árbol o la base difieren, o la evidencia es insuficiente, la certificación integral es obligatoria. No cambia la autorización de merges ni sus métodos ni ninguna validación pre-merge; no convierte el nuevo SHA en baseline de hito certificado (Q-X-41); una certificación interrumpida no se informa como APPROVED.
- **Filas afectadas:** ninguna fila del inventario (política de gates)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). La certificación integral posterior al merge puede omitirse exclusivamente cuando se cumplen todas estas condiciones: certificación integral pre-merge APPROVED; revisión independiente aprobada; candidato autorizado sin cambios; base certificada sin cambios; árbol integrado idéntico al certificado; submódulos idénticos; identidad del commit integrado y de sus padres verificada contra el método de merge; HEAD remoto y trazabilidad de evidencias verificados; controles dependientes del SHA, del historial o del entorno satisfechos; sin incidente de reproducibilidad relevante sin resolver que invalide la equivalencia. Si el árbol o la base difieren, o la evidencia es insuficiente, la certificación integral es obligatoria. No se modifican la autorización de merges ni sus métodos. La certificación pre-merge no cambia y no se debilita ninguna de sus validaciones. La equivalencia de árbol no convierte el nuevo SHA en baseline de hito certificado (Q-X-41). Una certificación interrumpida no se informa como APPROVED. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-56 — Los movimientos puros R100 cuentan cero líneas efectivas

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-17 (texto literal en docs/owner-batch-02.md, sección Q-X-55 y Q-X-56); Q-X-43; Q-X-52
- **Alternativas:** (a) los movimientos puros con blob y modo idénticos (R100) cuentan cero líneas efectivas y el límite de 400 líneas no cambia / (b) contar todo movimiento como líneas añadidas y borradas
- **Recomendación:** (a), ratificada por el Owner. Se mantiene el límite de 400 líneas y se informan tanto el conteo raw como el rename-aware. No es una excepción al límite (Q-X-52 sigue rechazada).
- **Filas afectadas:** ninguna fila del inventario (política de tamaño de PR)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). Los movimientos puros con blob y modo idénticos (R100) cuentan cero líneas efectivas. Se mantiene el límite de 400 líneas y se informan los conteos raw y rename-aware. (Owner (instrucción en la sesión), 2026-12-17)

### Q-X-57 — Persistencia independiente del almacenamiento (STR-004.A)

- **Estado:** aceptada
- **Evidencia:** docs/en|es/architecture/persistence.md; upstream/pekko persistence/src/main/scala/org/apache/pekko/persistence/journal/AsyncWriteJournal.scala:443-520, snapshot/SnapshotStore.scala:137-181, state/scaladsl/DurableStateUpdateStore.scala:29-63; persistence-query/src/main/scala/org/apache/pekko/persistence/query/ReadJournalProvider.scala:17-40; Q-X-10; Q-X-11; Q-X-38
- **Alternativas:** (a) adoptar el principio: Journal, Snapshot Store, Persistence Query y Durable State de Pekko 2.0.0 son contratos separados; kernel y dominio dependen sólo de ellos; los proveedores son adaptadores elegidos por configuración y conformes con el port del TCK de Pekko de cada contrato que declaran; reemplazo transparente sólo entre garantías declaradas iguales; migración de datos y transacciones quedan fuera de los contratos / (b) ligar la persistencia a un motor concreto desde el inicio / (c) no fijar principio hasta abrir STR-004 completo
- **Recomendación:** (a). Sólo documentación: no autoriza implementación, crates, proveedor ni base de datos de actores; PostgreSQL, Oracle, RocksDB y una base orientada a actores son ilustrativos; sin interfaces más allá de Pekko.
- **Filas afectadas:** ninguna fila del inventario (arquitectura de persistencia)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §7 Q-X-57): «Ratifico REG-Q-02, alternativa (a). Q-X-57 queda accepted exclusivamente respecto del principio de independencia del almacenamiento. Las declaraciones particulares de proveedores permanecen separadas y pendientes cuando corresponda. No considerar ratificada ninguna declaración de proveedor adicional mediante esta decisión.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §7, REG-Q-02 alternativa (a); fila existente Q-X-57 de docs/decisions/register.tsv. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-58 — Canal de los fallos recuperables: Result en los callbacks del actor

- **Estado:** aceptada
- **Evidencia:** docs/en|es/adr/0002-native-failure-model.md; crates/rakka-actor/src/actor/props.rs:54-142, actor/cell.rs:885-958, actor/fault.rs:620; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:212-245; Q-X-5; Q-X-11; Q-CELL-9
- **Alternativas:** (a) receive devuelve Result<Handled, Failure> y los behaviors, unhandled, los hooks de ciclo de vida, SupervisorHooks y Props::try_new devuelven Result<_, Failure>; Handled::Yes y Handled::No sustituyen al bool; catch_unwind queda como frontera de aislamiento y throw sale de los caminos recuperables de producción / (b) conservar el desenrollado como canal / (c) Result conservando bool como valor de éxito
- **Recomendación:** (a). Handled evita invertir el sentido de un bool y lleva must_use; su coste es nulo porque la firma cambia igual. La semántica de supervisión no cambia.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a). «Owner approves Q-X-58 through Q-X-62 and Q-MBX-24, with Panic → Restart as the default supervision directive.» «Preserve existing NonFatal behavior, supervision guarantees, lifecycle semantics and cause-chain safety.» No autoriza todavía implementación de producción. Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-59 — Representación de un fallo: Failure y FailureKind

- **Estado:** aceptada con cambios
- **Evidencia:** docs/en|es/adr/0002-native-failure-model.md; prototipo de sólo compilación en rakka-pending-2026-12-18/str-003-native-failure/prototype (prototype-check.log); crates/rakka-actor/src/actor/fault.rs:86,189-215,383-385,506-560, actor/cell.rs:115-127,203-215,1164-1179; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/Actor.scala:225-236; Q-CELL-6; Q-SUP-1; Q-SUP-6; Q-SUP-7; Q-DW-5
- **Alternativas:** (a) Failure clonable de una palabra que no implementa Error, con From genérico para errores del usuario, as_error, downcast_ref, is_same, severe y from_boxed, más FailureKind no exhaustivo (Recoverable, Severe, Panic, Killed, DeathPact, Initialization con fase, causa, fallo original y, en PreRestart, el tipo del mensaje en proceso); diagnóstico nativo sin texto estable / (b) Failure que implementa Error y sin From genérico / (c) tipo de error asociado en Actor
- **Recomendación:** (a). (b) obliga a map_err para errores de otros crates y (c) impide guardar un dyn Actor. Sustituye en parte la forma pública de Q-SUP-7; conserva la clasificación de Q-SUP-1 y los datos de Q-DW-5. No hay kind nativo para lo que NonFatal rechaza (Q-SUP-6). [Corrección 2026-12-18 tras la revisión independiente] PreRestart lleva message: Option<MessageType>, el TypeId del mensaje y no el mensaje: es lo mínimo que necesitan las ocho grabaciones cuyo texto nombra su clase o None. Q-SUP-10 (conservar el mensaje completo) sigue propuesta y no se responde aquí. El prototipo es anterior a este campo. Un panic conserva sólo su texto, como hoy.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a) con condiciones. «The native Failure API must not expose JVM exception names as the application programming model.» «Long cause-chain destruction safety must be demonstrated through runtime tests, not merely compile-only prototypes.» Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-60 — Directiva por defecto de FailureKind::Panic

- **Estado:** aceptada
- **Evidencia:** docs/en|es/adr/0002-native-failure-model.md; crates/rakka-actor/tests/classic_throwable_classification.rs:133 (un panic reinicia hoy) y :156 (un Error que escala por /user termina el sistema); Q-SUP-1; Q-X-5; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:218-223 y ActorRefProvider.scala:525-529
- **Alternativas:** (a) Escalate: un panic equivale a un Error; un panic en un actor de nivel superior con las estrategias por defecto termina el sistema; cambia la conducta actual / (b) Restart: un panic equivale a una RuntimeException; conserva la conducta actual; una estrategia propia puede escalar con kind()
- **Recomendación:** (b), recomendada por el análisis; la dirección inicial del Owner era (a), sujeta a su ratificación explícita. Los panics habituales de Rust (índice, aritmética, valor ausente) son RuntimeException en Pekko y reinician, y (a) deja que el defecto de un actor termine el sistema, contra el aislamiento que motivó Q-X-5.
- **Filas afectadas:** AC-SUP-004
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (b), Restart. «Owner approves Q-X-58 through Q-X-62 and Q-MBX-24, with Panic → Restart as the default supervision directive.» Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-61 — Throwable como infraestructura interna y acceso del arnés a la vista JVM

- **Estado:** aceptada con cambios
- **Evidencia:** docs/en|es/adr/0002-native-failure-model.md; crates/rakka-actor/Cargo.toml; tools/parity/replay.py:15; prototipo (n8: una aplicación no ve la vista en el build por defecto); Q-X-12; Q-X-46; Q-SUP-7
- **Alternativas:** (a) módulo privado siempre compilado, reexportado sólo con la feature privada __jvm-compat, que los tests y ejemplos activan con una dev-dependency de rakka-actor sobre sí mismo; un único cfg y ninguna conducta condicionada / (b) módulo público con doc(hidden) / (c) crate aparte de compatibilidad
- **Recomendación:** (a). Autoriza sólo ese cambio de Cargo.toml. (b) sigue siendo API alcanzable por una aplicación en el build por defecto; (c) necesita abrir las partes internas. Los comandos de tests, cobertura y replay no cambian. [Corrección 2026-12-18 tras la revisión independiente] Con (a) una dependencia que active la feature explícitamente sí ve la vista, sin soporte. Faltan por demostrar, en el slice que la añada, que no cambia la conducta (los mismos escenarios con ella y sin ella) y que cargo llvm-cov funciona con la dev-dependency. Throwable sigue público mientras una firma pública lo nombre y deja de serlo al eliminar el trait antiguo (Q-X-62).
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a) con condiciones. «Approve the narrowly scoped compatibility feature and dev-dependency described in Q-X-61.» «The compatibility feature must not change runtime behavior.» Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-62 — Transición temporal al modelo nativo y criterio de salida obligatorio

- **Estado:** aceptada con cambios
- **Evidencia:** docs/en|es/architecture/failure-migration.md; docs/en|es/adr/0002-native-failure-model.md; prototipo (puente genérico, n6 y n7); Q-X-52; Q-X-37
- **Alternativas:** (a) trait nativo en actor::Actor y trait antiguo en su ruta actual, adaptado por una única implementación genérica; cada actor se toca una vez; NF-20 elimina el trait antiguo antes del primer slice de supervisión de Typed, del cierre de M1 y de cualquier release / (b) métodos try_* temporales en el mismo trait, con un segundo pase de renombrado / (c) cambio rompedor directo
- **Recomendación:** (a). (b) toca dos veces 626 métodos; (c) no cabe en 400 líneas y Q-X-52 no admite excepciones. 20 slices y unas 5750 líneas estimadas, no 8 a 12. El plan llega en el segundo PR documental de STR-003, obligatorio, inmediato al primero y previo a todo slice de implementación.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a) con condiciones. «Approve the temporary dual-trait migration strategy, with mandatory elimination of the legacy trait.» «Approve the proposed 20-slice migration plan as a planning baseline, subject to measured slice sizes.» «The legacy Actor model must be removed before the first Typed supervision slice, M1 completion or any release, whichever occurs first.» Registrada en representación del Owner por su autorización expresa. (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-63 — Throwable desaparece del build nativo por defecto al terminar la transición

- **Estado:** aceptada
- **Evidencia:** docs/en|es/adr/0002-native-failure-model.md (Acceso a la vista JVM; Diagnóstico); docs/inventory/native-failure-inventory.tsv; instrucción del Owner de 2026-12-18 sobre STR-003 PR2, C-1; Q-X-61
- **Alternativas:** (a) el build por defecto no contiene Throwable; la vista JVM existe sólo con __jvm-compat y ningún módulo nativo depende de ella / (b) conservar Q-X-61: módulo privado siempre compilado
- **Recomendación:** (a), aceptada por el Owner. Cambia de Q-X-61 sólo «siempre compilado», desde el slice de eliminación. Los eventos llevan como datos el fallo y lo que se hacía, para que los textos de Pekko se escriban fuera del runtime.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a). «Throwable must disappear completely from the default native build after the transition. JVM compatibility may exist exclusively under __jvm-compat, with no dependency from native runtime modules toward compatibility modules.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-64 — Dónde vive el renderizador de textos de Pekko y si hace falta la feature __jvm-compat

- **Estado:** aceptada con cambios
- **Evidencia:** modelo sobre las grabaciones: 1538 textos en 274 grabaciones sin diferencias, con tres controles negativos; crates/rakka-actor/examples/classic-parity/scenario.rs:328-358,1597 (el arnés ya define sus clases y escribe sus nombres); Q-X-61; Q-X-63; Q-X-46
- **Alternativas:** (a) en el arnés (examples/classic-parity), que lee sólo valores públicos; sin feature ni dev-dependency, y Cargo.toml no cambia / (b) módulo del crate compilado sólo con __jvm-compat, con la dev-dependency de Q-X-61
- **Recomendación:** (a), aceptada por el Owner con una condición: que el replay nativo pruebe que los datos estructurados bastan. El modelo sobre las grabaciones es diagnóstico y no una prueba de paridad. Deja sin uso la feature, la dev-dependency y el cambio de Cargo.toml de Q-X-61. Si un slice demuestra que falta un dato que no debe ser público, la pregunta vuelve al Owner.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a) con una condición. «ACCEPT option (a). Move JVM diagnostic rendering entirely into the oracle harness. Remove the need for __jvm-compat and the corresponding Cargo.toml changes, provided native replay proves sufficient structured data.» «Treat render_proof.py as a diagnostic representability model, not proof of runtime behavioral parity. Require actual Rust replay before declaring compatibility complete.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-65 — Interrupción de hilos en la ejecución, la supervisión y el envío: qué se conserva de las 18 grabaciones

- **Estado:** aceptada con cambios
- **Evidencia:** docs/owner-batch-02.md (STR-003, segunda parte); rust/app-cases/ie-*, mb-0042; crates/rakka-actor/src/actor/cell.rs:714,956,1133; upstream/pekko actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:677-681, dungeon/FaultHandling.scala:226-234, dungeon/Dispatch.scala:136-141; Q-CELL-2
- **Alternativas:** (a) sin variante nativa: 16 casos se siguen reproduciendo, con el nombre del envoltorio escrito por la vista; ie-create-restart e ie-create-resume pasan a cases/not-applicable.tsv / (b) además, registrar los 16 como diferencias autorizadas / (c) una variante Interrupted en FailureKind
- **Recomendación:** (a), aceptada por el Owner sólo para los casos de interrupción identificados. En 16 casos la interrupción sólo cambia texto: directivas, orden, suspensión y limpieza son las de cualquier fallo. En los otros dos decide conducta: una creación interrumpida no se repite. Ningún código de producción produce una interrupción, así que (c) sería una variante sin productor. Las grabaciones no se editan.
- **Filas afectadas:** AC-CELL-021 ; AC-CELL-030 ; AC-SUP-011 ; AC-SUP-017
- **Unidades afectadas:** CELL
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a) con alcance limitado. «ACCEPT option (a), restricted to the explicitly identified JVM interruption cases. Preserve applicable lifecycle, cleanup, supervision and resource-management guarantees. Keep all original recordings immutable.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-66 — Iniciativa aparte para los nombres Java de los errores de dominio

- **Estado:** aceptada con cambios
- **Evidencia:** docs/en|es/architecture/failure-migration.md (Iniciativa diferida); once tipos con java_class o java_name; instrucción del Owner de 2026-12-18 sobre STR-003 PR2, C-4; Q-UTIL-17
- **Alternativas:** (a) inventariarlos ahora y migrarlos en una iniciativa acotada, después de la eliminación y antes del primer release, sin bloquear M1 / (b) incluirlos en la migración de fallos
- **Recomendación:** (a), aceptada por el Owner, con el hito «before the first release» y sin bloquear M1.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a) con un hito. «Inventory all eleven existing domain error types exposing JVM names. Their migration may be deferred to a separate bounded initiative.» «Do not block M1 solely because of diagnostic naming compatibility.» «Complete Java-name cleanup before the first release.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-67 — La línea base de 20 slices es una estimación y la sustituye el plan medido

- **Estado:** aceptada
- **Evidencia:** docs/en|es/architecture/failure-migration.md (Slices); instrucción del Owner de 2026-12-18 sobre STR-003 PR2, C-5; Q-X-62
- **Alternativas:** (a) plan medido que cubre todas las fronteras, con el límite de 400 líneas por slice y el plazo de Q-X-62 sin cambios / (b) mantener 20 slices como límite
- **Recomendación:** (a), aceptada por el Owner. El plan medido tiene 35 slices y unas 9150 líneas; es la línea base de planificación, no un compromiso fijo de implementación.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a). «The 20-slice baseline is an estimate, not a fixed limit.» «Accept 35 slices as the measured planning baseline, not a fixed implementation commitment.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-68 — Todos los errores de dominio con nombres Java, no sólo once (enmienda el alcance de Q-X-66)

- **Estado:** aceptada
- **Evidencia:** docs/en|es/architecture/failure-migration.md (Iniciativa diferida: los 25 tipos); crates/rakka-actor/src/actor/errors.rs:53-146 (nueve tipos que Q-X-66 no contaba); revisión independiente del PR2a, MINOR-3; Q-X-66; Q-UTIL-17
- **Alternativas:** (a) ampliar la iniciativa diferida de once tipos a todos los verificados, con el mismo hito y sin bloquear M1 / (b) dejar fuera los catorce que no se habían contado
- **Recomendación:** (a), aprobada por el Owner. Son 25 tipos públicos cuya API devuelve o imprime el nombre de una clase de la JVM: 20 con java_class o java_name, dos con simple_class_name y tres sólo en un texto. Enmienda sólo el número de Q-X-66: la iniciativa sigue aparte, antes del primer release y sin bloquear M1. No responde Q-UTIL-17 ni autoriza implementación.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se aprueba (a). «Owner approves extending the deferred initiative to all verified domain error types exposing unnecessary Java nomenclature, not just eleven.» Enmienda sólo el número de tipos de Q-X-66: su hito («Complete Java-name cleanup before the first release.») y que no bloquea M1 siguen vigentes. (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-69 — Excepción al límite de 400 líneas para toda la refactorización STR-003

- **Estado:** aceptada
- **Evidencia:** Q-X-52 (rechazó una excepción para S7 y pide autorización aparte para cada una); 386 implementaciones de Actor en 125 archivos comparten un trait; NF-1 mide 595 líneas
- **Alternativas:** (a) excepción específica para STR-003, en una rama, con cuatro revisiones independientes / (b) mantener el límite y los 35 slices
- **Recomendación:** (a), autorizada por el Owner. El límite general no cambia para las demás iniciativas y Q-X-52 sigue rechazada para S7. No rebaja TDD, cobertura, paridad ni revisión.
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se autoriza (a). «A specific exception to the 400-line limit for the entire STR-003 refactoring. Record it as a new Owner decision. The general limit remains unchanged for other initiatives.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-70 — STR-003 en seis bloques coordinados, sin segundo trait ni puente (sustituye la ejecución de Q-X-62 y la línea base de Q-X-67)

- **Estado:** aceptada
- **Evidencia:** docs/en|es/architecture/failure-migration.md (Slices); Q-X-62 descartó el cambio directo sólo por el límite de 400 líneas, que Q-X-69 exceptúa
- **Alternativas:** (a) una rama con seis bloques, revisiones C1 a C4, certificación completa externa en C2 y C4 y un commit de merge / (b) de tres a seis PR / (c) los 35 slices con dos traits
- **Recomendación:** (a), autorizada por el Owner. Conserva las demás decisiones de arquitectura y el plazo de eliminación de Q-X-62. El momento de Stash en Q-MBX-24 pasa de la integración de NF-2 a la de esta rama. Integrar, también en C2, exige autorización aparte. Sin certificación posterior al merge (Q-X-55).
- **Filas afectadas:** ninguna fila cambia de estado (arquitectura)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se autoriza (a). «Replace the transitional execution strategy of Q-X-62 and the 35-slice baseline of Q-X-67 with the six-block coordinated plan. Preserve all accepted architectural decisions and the mandatory removal deadline.» «Authorize the merge-commit strategy to preserve bisectable implementation commits. Actual integration still requires final Owner authorization.» «The C2 early integration option requires separate Owner authorization.» «No permanent transitional trait or compatibility bridge.» «No post-merge certification.» (Owner (instrucción en la sesión), 2026-12-18)

### Q-X-71 — M1 pasa a ser Syntegrity Platform Ready e incluye el runtime distribuido

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-19 (RAT-01; texto literal en docs/owner-batch-02.md, sección RAT-01); AUD-01R R-020; Q-X-36; Q-X-37; Q-X-39
- **Alternativas:** (a) M1 es Syntegrity Platform Ready, con runtime de aplicaciones distribuido / (b) conservar M1 Syntegrity Development Ready / (c) conservar M1 y mover lo distribuido a M2
- **Recomendación:** (a), ratificada por el Owner. Sustituye sólo lo que contradice: la definición de M1 de Q-X-36 y la cláusula de Q-X-39 que deja la distribución fuera de M1. Se conservan Pekko First, Apache Pekko 2.0.0 como referencia, la implementación nativa en Rust, Typed obligatorio (Q-X-37), la migración completa como objetivo (Q-X-38) y la autorización del Owner para cada divergencia. El alcance exacto, el cierre de dependencias, los límites de módulo, el orden, los hitos intermedios y los criterios de aceptación NO están ratificados: los fijan AUD-02, AUD-02R, AUD-03, AUD-04 y AUD-05. No redefine M2, M3 ni M4; no modifica D-PR-11 ni aprueba Durable State; D-PR-5, D-PR-7, D-PR-9, D-PR-10, Q-X-57 y ADX-001 siguen abiertas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). M1 será Syntegrity Platform Ready, incluyendo runtime distribuido. El alcance, el cierre de dependencias y los criterios se determinan en AUD-02 a AUD-05; no se redefinen M2, M3 ni M4. Texto literal en docs/owner-batch-02.md, sección RAT-01. (Owner (instrucción en la sesión), 2026-12-19)

### Q-X-72 — M0 Certified Baseline: cf7c621e

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-19 (RAT-01); AUD-01R R-034; Q-X-41
- **Alternativas:** (a) designar cf7c621ef3778d8b95c873fc78fa0736fd1c054f / (b) designar 6c8d93bd y certificarlo de nuevo
- **Recomendación:** (a), ratificada por el Owner. cf7c621e tiene un gate externo APPROVED sobre su SHA y árbol exactos y es ancestro de la rama de integración. 6c8d93bd (SHA auditado) tiene el mismo árbol pero no hereda la certificación (Q-X-41). La designación no declara cumplidos otros criterios de M0.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). cf7c621ef3778d8b95c873fc78fa0736fd1c054f es el M0 Certified Baseline; la certificación no se transfiere a 6c8d93bd (Q-X-41). Texto literal en docs/owner-batch-02.md, sección RAT-01. (Owner (instrucción en la sesión), 2026-12-19)

### Q-X-73 — Gobierno del backlog: contratos como fuente técnica, GitHub como gestor operativo

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-19 (RAT-01); AUD-01R R-007, R-009
- **Alternativas:** (a) contratos y registros como fuente de verdad técnica; GitHub gestiona hitos, troncales, épicas, issues, dependencias, PR y avance / (b) GitHub como fuente única
- **Recomendación:** (a), ratificada por el Owner. Un PR mergeado o un issue cerrado no completan un contrato; la cobertura no mide completitud funcional. STR-006 hará la conciliación después de la investigación y la planificación; RAT-01 no crea hitos, épicas, etiquetas ni issues.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). Los contratos son la fuente de verdad técnica y GitHub el gestor operativo. Texto literal en docs/owner-batch-02.md, sección RAT-01. (Owner (instrucción en la sesión), 2026-12-19)

### Q-X-74 — Cierre del issue #283 con evidencia

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-19 (RAT-01); AUD-01R R-009; Q-CELL-1; AC-CELL-005
- **Alternativas:** (a) cerrar #283 con evidencia / (b) dejarlo abierto
- **Recomendación:** (a), autorizada por el Owner. Sólo #283. Registro: docs/owner-batch-02.md, sección RAT-01. No cambia el estado de ninguna fila del inventario.
- **Filas afectadas:** ninguna fila del inventario (gestión operativa)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). Cierre del issue #283 con evidencia; sólo #283. Texto literal en docs/owner-batch-02.md, sección RAT-01. (Owner (instrucción en la sesión), 2026-12-19)

### Q-X-75 — Las ocho divergencias sin autorización se resuelven en un lote del Owner independiente

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-19 (RAT-01); AUD-01R R-021
- **Alternativas:** (a) lote independiente con comportamiento real de Pekko y de Rakka, evidencia, alternativas, compatibilidad y recomendación / (b) resolverlas dentro de RAT-01
- **Recomendación:** (a), ratificada por el Owner. Sólo ordena el procedimiento: no acepta, rechaza ni retira Q-EVT-9, Q-MBX-20, Q-CELL-12, Q-SCH-5, Q-SUP-10, Q-SUP-14, Q-SER-8 ni Q-SUP-5, que conservan su estado.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). Las ocho divergencias se resuelven en un Owner batch independiente; ninguna cambia de estado. Texto literal en docs/owner-batch-02.md, sección RAT-01. (Owner (instrucción en la sesión), 2026-12-19)

### Q-X-76 — AUD-02: investigación del runtime distribuido de Apache Pekko 2.0, sin implementación

- **Estado:** aceptada
- **Evidencia:** Instrucción explícita del Owner del 2026-12-19 (RAT-01); AUD-01R
- **Alternativas:** (a) autorizar AUD-02 con alcance distribuido y sin implementación / (b) no autorizarla
- **Recomendación:** (a), autorizada por el Owner. Sólo investigación. Excluye implementación en Rust, ratificación de arquitectura, elección de base de datos o transporte, ratificación de Tokio, selección o fijación de upstreams externos, identificadores permanentes de contrato, alcance final de hitos y creación de backlog en GitHub.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Se ratifica (a). AUD-02 con alcance distribuido, sólo investigación y sin implementación. Texto literal en docs/owner-batch-02.md, sección RAT-01. (Owner (instrucción en la sesión), 2026-12-19)

### Q-X-77 — Interoperabilidad de clusters con nodos Apache Pekko JVM

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-20 (AUD-03C-OWNER-AUTHORIZATION, D-1); AUD-03A/owner-decisions.md §5; A2R2-08
- **Alternativas:** (a) sí, certificada / (b) no se promete; rechazo explícito del nodo ajeno / (c) no, con formato propio
- **Recomendación:** (b), ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-77.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (D-1): «Decisión: B. No se requiere un cluster mixto compuesto por nodos Rakka y nodos Apache Pekko JVM. Rakka deberá definir sus propias garantías de interoperabilidad entre nodos compatibles. La preservación de conceptos, identificadores o convenciones de Pekko podrá evaluarse cuando tenga valor arquitectónico, sin convertirla en una obligación de compatibilidad binaria. Los nodos incompatibles deberán rechazarse mediante un comportamiento explícito y diagnosticable. La interoperabilidad con clusters Pekko queda fuera del alcance actual.» Origen: OQ-03A-03 (AUD-03C-OWNER-AUTHORIZATION/owner-ratification.md, mensaje 1, D-1). Texto completo en docs/owner-batch-02.md, sección AUD-03C. (Owner (instrucción en la sesión), 2026-12-20)

### Q-X-78 — Compatibilidad de bytes persistidos con Apache Pekko (D-PR-10)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-20 (AUD-03C-OWNER-AUTHORIZATION, D-2); AUD-03A/owner-decisions.md §6; AUD-02-FIX/persistence-cqrs.md §5
- **Alternativas:** (a) sobre, snapshots e ids compatibles / (b) formato propio con versión / (c) sólo lectura de lo escrito por Pekko
- **Recomendación:** (b), ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-78.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (D-2): «Decisión: B. Rakka no está obligado a leer ni producir los mismos bytes persistidos que Apache Pekko. Se autoriza diseñar formatos de persistencia propios, explícitamente versionados y sujetos a garantías de evolución y recuperación. Separar rigurosamente: - Equivalencia semántica. - Compatibilidad de API. - Compatibilidad de protocolo de red. - Compatibilidad de formatos persistidos. - Compatibilidad entre versiones de Rakka. D-PR-10 debe aplicarse exclusivamente dentro de su alcance sobre formatos persistidos. La decisión no autoriza excepciones generales a los contratos semánticos ni a los oráculos existentes. Cuando corresponda, AUD-03G.1 deberá proponer una forma de verificar equivalencia semántica sin exigir identidad binaria con Pekko. No se autoriza modificar todavía los oráculos ni sus golden files.» Origen: OQ-03A-04 y D-PR-10 (AUD-03C-OWNER-AUTHORIZATION/owner-ratification.md, mensaje 1, D-2). Texto completo en docs/owner-batch-02.md, sección AUD-03C. (Owner (instrucción en la sesión), 2026-12-20)

### Q-X-79 — Reserva de contexto en el sobre de mensaje

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-20 (AUD-03C-FIX/owner-authorization.md §1, punto 4); alcance en AUD-03C-CLOSE/owner-ratification.md §1, cláusulas 5 a 7; AUD-03C/context-identity-authority.md; resolución RC-01 del Owner (AUD-03G.1-OWNER-AUTHORIZATION/owner-ratification.md)
- **Alternativas:** X1 nada / X2 campo opaco opcional / X1 + X3 nada, con fronteras escritas
- **Recomendación:** X1 + X3, ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-79. Lectura, no texto literal: el Owner confirmó en RC-01 (AUD-03G.1) el alcance estrecho, es decir CTX-01, CTX-02 y CTX-06, OQ-R-02 como principio y OQ-R-03 dentro de su alcance ratificado. CTX-03, CTX-04, CTX-05, CTX-07 y las fronteras PB-01 a PB-11 no quedan ratificadas por esta decisión.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03C-FIX, punto 4): «Acepto OQ-03A-06, alternativa X1 + X3, incluyendo la preservación del sobre de mensaje y la separación entre contexto y autoridad.» Texto literal posterior relacionado del Owner (AUD-03C-CLOSE, cláusulas 5 a 7): «Ratifico OQ-R-01, alternativa (iii): CTX-01, CTX-02 y CTX-06. Las restantes reglas serán decididas en sus etapas correspondientes.» «Ratifico OQ-R-02 como principio arquitectónico, conservando las once fronteras de propagación como propuestas.» «Ratifico OQ-R-03: las colas deben preservar el sobre original del mensaje.» Resolución explícita del Owner sobre el alcance (AUD-03G.1, RC-01): «Confirmo el alcance estrecho de OQ-03A-06. La resolución X1 + X3 debe interpretarse dentro de las cláusulas posteriores ratificadas del Owner: - CTX-01. - CTX-02. - CTX-06. - OQ-R-02 como principio. - OQ-R-03 dentro de su alcance ratificado. CTX-03, CTX-04, CTX-05, CTX-07 y PB-01 a PB-11 no se consideran ratificados por esta resolución. La decisión específica OD-G1-08 alcanza únicamente la parte de formatos de PB-10 definida anteriormente. Preservar todas las fuentes del conflicto y registrar esta resolución explícita, sin alterar el texto histórico.» Origen: OQ-03A-06 (AUD-03C-FIX/owner-authorization.md §1, punto 4; AUD-03C-CLOSE/owner-ratification.md §1; AUD-03G.1-OWNER-AUTHORIZATION/owner-ratification.md, RC-01). Texto completo y fuentes del conflicto en docs/owner-batch-02.md, sección AUD-03C. (Owner (instrucción en la sesión), 2026-12-20)

### Q-X-80 — Nivel de promesa de G1: sin resultado absoluto

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, G1); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-01; OQ-03A-09; JQ-03; Q-X-35
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-A1, JM-G1)
- **Recomendación:** (a) con cambios, ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-80. Lectura del Architect, no texto literal: G1 no se promete como resultado absoluto; los mecanismos de Pekko de JM-G1 se ratifican como V-01 con los supuestos A1 a A6, sus límites y los contraejemplos CE-1 a CE-7; JK-05 distingue cuatro clases de mecanismo (detección con reacción, prevención por tiempo, prevención por orden de protocolo y exclusión efectiva). G1 no ofrece la cuarta clase, exclusión efectiva; G2 sólo la ofrece mediante proveedores que declaran y demuestran esa capacidad; esta lectura no amplía la promesa de G1.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción): «Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, G1): «No se promete como resultado absoluto una única entidad activa por identificador. Se ratifican los mecanismos semánticos enumerados en JM-G1, conservando sus supuestos, limitaciones y contraejemplos. Distinguir prevención por tiempo, prevención por protocolo y detección con reacción.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, subsección G1. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-81 — Línea base del journal; PD-11 y PD-06 opcionales; RF-14 no adoptado

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, G2 y Otras capacidades); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-02; C-E-01a; C-E-01b; Q-JC-E-01
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-A1, C-E-01a y C-E-01b)
- **Recomendación:** (a) con cambios, ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-81. Lectura del Architect, no texto literal: se conserva el contrato de journal de Pekko; PD-11 y PD-06 son capacidades opcionales declaradas; un duplicado bajo PD-11 es un fallo de escritura; no se añade identidad del escritor a los metadatos de snapshot. Precedencia: en todo lo que afecte a la exclusión de escritura, las resoluciones finales OC-FINAL-01 y OC-FINAL-02 del Owner, registradas en Q-X-82, prevalecen sobre la formulación de G2 considerada aisladamente (por ejemplo, una época ausente, obsoleta o no concedida es un fallo de la operación, no un rechazo recuperable); el literal del Owner de esta fila no se modifica.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción): «Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, G2): «La exclusión de escritura es una capacidad opcional del proveedor, no una exigencia universal. Cuando se ofrece: - El almacenamiento emite épocas durables, monotónicas y linealizables por persistence id. - La recuperación obtiene la época antes de leer el número de secuencia más alto y reproducir eventos. - Toda escritura y eliminación de eventos y snapshots lleva la época. - La validación de la época y la mutación protegida son atómicas. - Únicamente se acepta la época vigente efectivamente concedida. - Se rechazan las operaciones sin época, con época obsoleta o con época no concedida. - La negativa debida a una época obsoleta se informa como fallo de la operación correspondiente. - Se conserva la distinción entre fallo de escritura y rechazo de escritura. - El fallo de persistencia de una encarnación obsoleta debe seguir el contrato de terminación correspondiente. La encarnación que obtuvo la época vigente tiene autoridad de escritura, aunque no sea la que el runtime distribuido considera actualmente propietaria. No se garantiza disponibilidad ante competencia entre encarnaciones. Incorporar JX-G2-09, incluyendo epoch ping-pong, como contraejemplo INFERRED no ejecutado.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, Otras capacidades): «PD-11 y PD-06 permanecen como capacidades opcionales declaradas. No se adopta RF-14.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, subsecciones G2 y Otras capacidades. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-82 — Exclusión de escritura como capacidad opcional declarada, con autoridad de escritura e informe de rechazo

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, G2; AUD-03DE-CLOSE/owner-ratification.md §2, OC-FINAL-01 y OC-FINAL-02); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-03; C-E-01a (e); Q-JC-E-10; OX-01
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-A1, C-E-01a (e))
- **Recomendación:** (a) con cambios, ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-82. Lectura del Architect, no texto literal: épocas durables, monotónicas y linealizables emitidas por el almacenamiento; la época se obtiene antes de leer el número de secuencia más alto; la llevan las escrituras y eliminaciones de eventos y snapshots; validación atómica; sólo se acepta la época vigente concedida; tres nociones (época vigente, época conocida, autoridad de escritura); la pérdida de la respuesta que concede una época no restablece épocas anteriores; una época ausente, obsoleta o no concedida se rechaza y se informa como fallo de la operación, no como rechazo recuperable; las consecuencias de un fallo de escritura de eventos no se extienden automáticamente a fallos de snapshots o eliminaciones; no se promete disponibilidad, recuperación automática, reintento ni adquisición idempotente; JX-G2-09 (a) a (c) como contraejemplo INFERRED, no ejecutado.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción): «Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, G2): «La exclusión de escritura es una capacidad opcional del proveedor, no una exigencia universal. Cuando se ofrece: - El almacenamiento emite épocas durables, monotónicas y linealizables por persistence id. - La recuperación obtiene la época antes de leer el número de secuencia más alto y reproducir eventos. - Toda escritura y eliminación de eventos y snapshots lleva la época. - La validación de la época y la mutación protegida son atómicas. - Únicamente se acepta la época vigente efectivamente concedida. - Se rechazan las operaciones sin época, con época obsoleta o con época no concedida. - La negativa debida a una época obsoleta se informa como fallo de la operación correspondiente. - Se conserva la distinción entre fallo de escritura y rechazo de escritura. - El fallo de persistencia de una encarnación obsoleta debe seguir el contrato de terminación correspondiente. La encarnación que obtuvo la época vigente tiene autoridad de escritura, aunque no sea la que el runtime distribuido considera actualmente propietaria. No se garantiza disponibilidad ante competencia entre encarnaciones. Incorporar JX-G2-09, incluyendo epoch ping-pong, como contraejemplo INFERRED no ejecutado.» Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-01, autoridad de escritura): «Confirmo la interpretación de FF-02. Distinguir: 1. Época vigente: última época emitida durablemente por el almacenamiento para ese persistence id. 2. Época conocida: época efectivamente recibida por una encarnación. 3. Autoridad de escritura: capacidad de presentar la época vigente concedida y superar su validación atómica junto con la operación. La pérdida de la respuesta que concede una época no restablece la validez de épocas anteriores. No se promete recuperación automática de esa autoridad, disponibilidad ni un mecanismo concreto de reintento o adquisición idempotente. Incorporar el caso de pérdida de respuesta como contraejemplo INFERRED, no ejecutado.» Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-02, operaciones no autorizadas): «Toda operación protegida que presente una época ausente, obsoleta o no concedida debe ser rechazada por el almacenamiento e informada al runtime como fallo de la operación correspondiente, no como rechazo recuperable del contrato de persistencia. No extender automáticamente a fallos de snapshots o eliminaciones las consecuencias propias de un fallo de escritura de eventos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, subsección G2; AUD-03DE-CLOSE/owner-ratification.md §2, bloques OC-FINAL-01 y OC-FINAL-02. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-83 — Exposición de capacidades y capacidades exigidas

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, Selección de garantías); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-04; R-08 opción (5b); OX-02
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (R-08)
- **Recomendación:** (5b), ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-83. Lectura del Architect, no texto literal: el runtime expone las capacidades declaradas; un despliegue puede exigir capacidades y se rechaza el arranque si falta alguna; no hay degradación silenciosa; la comprobación lee declaraciones y queda acotada por su veracidad (FRW-03).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción): «Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, Selección de garantías): «Ratifico la opción adicional R-08, apartado (5b). El runtime expone las capacidades declaradas de cada proveedor. Un despliegue puede exigir determinadas capacidades y debe rechazar el arranque si el proveedor no ofrece alguna de las exigidas. No se permite degradación silenciosa de garantías requeridas.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, subsección Selección de garantías. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-84 — Evidencia de las capacidades añadidas

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, Evidencia); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-05; EVP V-02; EC-6
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (R-22)
- **Recomendación:** Ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-84. Lectura del Architect, no texto literal: V-02 con conformidad EC-6, valores escritos a mano y revisados por quien no es el autor; la declaración no es evidencia; FIJ-S01 a FIJ-S03 y JX-G2-09 (c); no son evidencia de G1 ni de G3.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción): «Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, Evidencia): «Las capacidades nativas añadidas son V-02 y requieren conformidad EC-6. La declaración del proveedor por sí sola no constituye evidencia. Incorporar los escenarios de R-22: - Adquisición concurrente de épocas. - Escritura concurrente con incremento de época. - Recuperación iniciada por una encarnación obsoleta. Estas capacidades no demuestran G1 ni protegen efectos externos G3.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 5, subsección Evidencia. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-85 — Oferta y valor predeterminado del filtro de replay

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 6, DG-A2); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-06; C-E-06 Q2; FP-03; FP-09c; regla de divergencias de AGENTS.md
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-A2, A2-ii)
- **Recomendación:** A2-ii con cambios, ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-85. Lectura del Architect, no texto literal: se ofrecen cuatro modos; `fail` es el predeterminado de Rakka, divergencia autorizada respecto de repair-by-discard-old de Pekko; la reparación sólo por elección explícita; en fail y warn no se descarta ningún evento como reparación y en fail el replay fracasa (RF-05e); las reglas completas prevalecen; sólo actúa en el replay del journal; FP-09c sólo para registros no decodificables. Pendiente: anotación Q: y registro de divergencia del oráculo (DOC-12).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §6 Ratificación DG-A2): «Ratifico el ofrecimiento de los cuatro modos de replay filter: - repair-by-discard-old - fail - warn - off Selecciono A2-ii: fail como valor predeterminado de Rakka. Autorizo expresamente esta divergencia respecto del valor predeterminado de Pekko, motivada por evitar la recuperación automática de un estado potencialmente inconsistente mediante descarte de eventos. La semántica de los cuatro modos conserva sus respectivos contratos documentados. repair-by-discard-old permanece disponible mediante elección explícita. Incorporar la aclaración de R-09 a FP-03 para el modo que permite descarte, así como las limitaciones de R-21. Las reglas efectivas completas del filtro, incluyendo los descartes del escritor actual con secuencias inferiores, prevalecen sobre cualquier resumen incompleto. El descarte no constituye protección frente a pérdida de eventos confirmados. El filtro sólo actúa durante replay del journal. No protege snapshots, consultas ni eventos ya liberados de su ventana. FP-09c queda confirmado exclusivamente para registros no decodificables. No elevar los estados INFERRED o NOT VERIFIED por ejecución.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 6. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-86 — Estado del coordinador, CPX-03 y almacenes de remember-entities

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, DG-B1); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-07; OQ-03A-10; CPX-03; Q-JC-E-07; Q-JC-E-08; Q-X-38
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-B1)
- **Recomendación:** OQ-03A-10 (a), CPX-03 (a), DG-B1-S (s1), ratificadas por el Owner; texto literal en owner-decisions.tsv, fila Q-X-86. Lectura del Architect, no texto literal: paridad con Pekko, sin época de coordinador por ahora; modo state-store de persistencia excluido; ambos almacenes de remember-entities en alcance. CPX-03 también satisface NO LEGACY BY DEFAULT.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción): «Ratifico los textos del revisor independiente, con sus enmiendas, para:» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B1): «- DG-B1: OQ-03A-10 (a), CPX-03 (a), DG-B1-S (s1). Incorporar R-13.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor): «Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos): «No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, apartado DG-B1. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-87 — Contrato de transporte antes del mecanismo

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, DG-B2); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-08; ADX-001; D-PR-12
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-B2)
- **Recomendación:** OQ-03A-07 (d) y OQ-03A-08 (a), ratificadas por el Owner; texto literal en owner-decisions.tsv, fila Q-X-87. Lectura del Architect, no texto literal: OQ-03A-07 (d) con la frase sobre el protocolo de red; OQ-03A-08 (a) con la puerta FIJ-07.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción): «Ratifico los textos del revisor independiente, con sus enmiendas, para:» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B2): «- DG-B2: OQ-03A-07 (d), OQ-03A-08 (a). Incorporar R-12.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor): «Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos): «No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, apartado DG-B2. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-88 — Frontera de nodo y contexto

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, DG-B3); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-09; DO-14; Q-X-79
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-B3)
- **Recomendación:** CTX-05 (a), PB-10 (a), RV-01 (b), C-E-05 (a), ratificadas por el Owner; texto literal en owner-decisions.tsv, fila Q-X-88. Lectura del Architect, no texto literal: CTX-05 se responde aquí; CTX-03 y CTX-04 quedan para AUD-03F.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción): «Ratifico los textos del revisor independiente, con sus enmiendas, para:» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B3): «- DG-B3: CTX-05 (a), PB-10 (a), RV-01 (b), C-E-05 (a).» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor): «Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos): «No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, apartado DG-B3. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-89 — Identidad, versionado y admisión de formatos

- **Estado:** aceptada con cambios
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, DG-B4); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-10; Q-X-77; Q-X-78; DO-01 a DO-07
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-B4)
- **Recomendación:** FP-05 (a), C-E-07 (a), FP-R2 (a), C-E-08 (b), IDB-01 (b), MOM-01 (c) con portador (a1) y MOM-01-S (r1) con la aclaración R-11, ratificadas por el Owner; texto literal en owner-decisions.tsv, fila Q-X-89. Lectura del Architect, no texto literal: obligación DOJ-16 (ED-06).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción): «Ratifico los textos del revisor independiente, con sus enmiendas, para:» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B4): «- DG-B4: FP-05 (a), C-E-07 (a), FP-R2 (a), C-E-08 (b), IDB-01 (b), MOM-01 (c) con carrier (a1), MOM-01-S (r1) con la aclaración R-11.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor): «Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos): «No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, apartado DG-B4. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-90 — Independencia del almacenamiento y alcance de persistencia

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, DG-B5); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-11; Q-X-57; D-PR-11
- **Alternativas:** Las alternativas del revisor figuran en AUD-03DE-JOINT-FINAL/review-evidence/AUD-03DE-JOINT-R-owner-decisions.md (DG-B5)
- **Recomendación:** C-E-03 (a), C-E-04 (a) y C-E-11 (a), ratificadas por el Owner; texto literal en owner-decisions.tsv, fila Q-X-90. Lectura del Architect, no texto literal: C-E-03 se ratifica junto con DG-A1; las declaraciones de proveedor no ratificadas siguen pendientes y las garantías dependientes, condicionales. La fila propia de Q-X-57 se registra aparte, con alcance limitado al principio.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción): «Ratifico los textos del revisor independiente, con sus enmiendas, para:» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B5): «- DG-B5: C-E-03 (a), C-E-04 (a), C-E-11 (a).» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, C-E-03): «C-E-03 queda ratificada conjuntamente con DG-A1.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor): «Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.» Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos): «No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 7, apartado DG-B5. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-91 — Valores seguros por defecto y vía de evidencia (diferida)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C1); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-12; G-TS-01
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-91. Lectura del Architect, no texto literal: SEC-01 a SEC-04 hasta la épica de transporte y seguridad; NOC-01 hasta AUD-03G.2. Condiciones selladas que se conservan: DEF-C1-1 a DEF-C1-5 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv). Es la decisión de diferir; no acepta por anticipado las funcionalidades diferidas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C1): «Diferida expresamente por el Owner (DG-C1): SEC-01 a SEC-04 hasta la épica de transporte y seguridad, y NOC-01 hasta AUD-03G.2.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C1. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-92 — Mecanismos de transporte accidentales (diferida)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C2); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-13; Q-X-38; Q-X-98
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-92. Lectura del Architect, no texto literal: CPX-01 y CPX-02 hasta la épica de transporte, sujetas a Q-X-38 y NO LEGACY BY DEFAULT. Condiciones selladas que se conservan: DEF-C2-1 y DEF-C2-2 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv). Es la decisión de diferir; no acepta por anticipado las funcionalidades diferidas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C2): «Diferida expresamente por el Owner (DG-C2): CPX-01 y CPX-02 hasta la épica de transporte, sujetas a Q-X-38 y NO LEGACY BY DEFAULT.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C2. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-93 — Alcance de la evidencia, oráculo e inyección de fallos (diferida)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C3); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-14; Q-X-46; Q-X-12; D-PR-8
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-93. Lectura del Architect, no texto literal: ORC-01 y C-E-10 hasta AUD-03G.2; C-E-09 hasta antes de cualquier slice del oráculo de persistencia; D-PR-8 sin cambios; la tarea de inyección de fallos requiere autorización separada bajo Q-X-46. Condiciones selladas que se conservan: DEF-C3-1 a DEF-C3-4 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv). En particular DEF-C3-4: la tarea de inyección de fallos es posterior a JC-21 sobre el hash de ese paquete, es una tarea futura bajo Q-X-46 que debe incorporar los tres escenarios de R-22 (adquisición concurrente de épocas, escritura concurrente con incremento de época y recuperación iniciada por una encarnación obsoleta; FIJ-S01 a FIJ-S03), y no se autoriza todavía ninguna herramienta de inyección de fallos; D-PR-8 no se amplía. Es la decisión de diferir; no acepta por anticipado las funcionalidades diferidas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C3): «Diferida expresamente por el Owner (DG-C3): - ORC-01 hasta AUD-03G.2. - C-E-09 hasta antes de cualquier slice del oráculo de persistencia. - C-E-10 hasta AUD-03G.2. - D-PR-8 permanece sin cambios. - La tarea de inyección de fallos requiere autorización separada bajo Q-X-46.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C3. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-94 — Calificadores de recuperación (diferida)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C4); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-15; AM-06
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-94. Lectura del Architect, no texto literal: C-E-06 Q1, Q3 y Q4, FP-06d y FP-09d hasta antes del cierre de las garantías de recuperación. Condiciones selladas que se conservan: DEF-C4-1 a DEF-C4-5 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv). Es la decisión de diferir; no acepta por anticipado las funcionalidades diferidas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C4): «Diferida expresamente por el Owner (DG-C4): C-E-06 Q1, Q3, Q4, FP-06d y FP-09d hasta antes del cierre de las garantías de recuperación.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C4. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-95 — Detalles de formatos persistidos (diferida)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C5); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-16; Q-X-77; Q-X-78
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-95. Lectura del Architect, no texto literal: Ventana de compatibilidad hacia adelante de C-E-07, subpregunta de rolling update de C-E-08 y C-E-12 hasta antes del primer codec persistido nativo; C-E-13 hasta antes del primer registro persistido. Condiciones selladas que se conservan: DEF-C5-1 a DEF-C5-4 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv). Es la decisión de diferir; no acepta por anticipado las funcionalidades diferidas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C5): «Diferida expresamente por el Owner (DG-C5): ventana de compatibilidad hacia adelante de C-E-07, subpregunta de rolling update de C-E-08 y C-E-12 hasta antes del primer codec persistido nativo. C-E-13 hasta antes del primer registro persistido.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C5. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-96 — Lado de lectura (diferida)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C6); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-17; -
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-96. Lectura del Architect, no texto literal: C-E-02 hasta investigar Projection en una tarea autorizada y antes de establecer contratos del read side; los contratos de query E-G-25 y E-G-26 siguen vigentes. Condición sellada que se conserva: DEF-C6-1 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv). Es la decisión de diferir; no acepta por anticipado las funcionalidades diferidas.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C6): «Diferida expresamente por el Owner (DG-C6): C-E-02 hasta que se haya investigado Projection en una tarea autorizada y antes de establecer contratos del read side. Los contratos de query E-G-25 y E-G-26 permanecen vigentes.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C6. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-97 — Puerta de inventario INV-01 antes de implementar filas distribuidas (DG-C7)

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (mensaje AUD-03DE-REGISTRY, §5, DG-C7); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-18; Q-X-38
- **Alternativas:** (a) diferir expresamente, con condición de entrada (REG-Q-01 (a)) / (b) dejar la cuestión como pregunta abierta, estado proposed / (c) agregar un estado deferred al vocabulario del registro (tarea aparte, cambia tools/package)
- **Recomendación:** (a), ratificada por el Owner (REG-Q-01); texto literal en owner-decisions.tsv, fila Q-X-97. Lectura del Architect, no texto literal: INV-01 es condición previa de cualquier implementación de filas distribuidas; la clasificación de deprecaciones y legacy forma parte del inventario; no se autoriza ejecutar el inventario ni eliminar código; no se crea tarea. Condición sellada que se conserva: DEF-C7-1 (AUD-03DE-JOINT-FINAL/deferred-decisions.tsv).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C7): «Ratifico DG-C7: INV-01 constituye una condición previa obligatoria para cualquier implementación de filas distribuidas. La clasificación de deprecaciones y legacy es parte del inventario. No autorizo todavía la ejecución del inventario ni eliminaciones de código.» Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido): «Ratifico REG-Q-01, alternativa (a). Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.» Origen: mensaje AUD-03DE-REGISTRY (Owner, 2026-12-21) §5, DG-C7. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-98 — NO LEGACY BY DEFAULT

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, segundo bloque pegado; AUD-03DE-CLOSE/owner-ratification.md §2, OC-FINAL-03); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-19; Q-X-38; Q-X-35; Q-X-77
- **Alternativas:** (a) principio transversal vinculante / (b) criterio por defecto sin autorización por categoría / (c) no adoptar; el candidato 'refina Q-X-38' se sustituyó porque prejuzgaba la relación (FRF-02)
- **Recomendación:** Ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-98. Lectura del Architect, no texto literal: principio transversal vinculante de nueve puntos (NL-01 a NL-06); la relación con Q-X-38 es la que declara el Owner en OC-FINAL-03 y se registra en Q-X-100; coherente con Q-X-35 y Q-X-77. El principio abarca los ítems 1 a 9; la instrucción posterior del encargo sobre no abrir otra auditoría no forma parte de él. RP-19 y RP-20, citados en el literal de OC-FINAL-03, son identificadores de la propuesta documental, no del registro (véase Q-X-100).
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, principio NO LEGACY BY DEFAULT): «Incorporo el siguiente principio arquitectónico transversal y vinculante para Rakka Platform: NO LEGACY BY DEFAULT. 1. Rakka no tiene como objetivo la compatibilidad con versiones históricas de Apache Pekko ni la migración de aplicaciones existentes. 2. Queda excluida por defecto la incorporación de APIs, módulos, mecanismos y configuraciones formalmente deprecados, obsoletos o mantenidos exclusivamente por retrocompatibilidad histórica. 3. Cuando un mecanismo deprecado sostenga una garantía semántica relevante, preservar la garantía mediante su alternativa vigente o una solución nativa de Rust. 4. No confundir una API madura y vigente con una API obsoleta. 5. Toda excepción requiere justificación arquitectónica, evidencia y autorización expresa del Owner. 6. Incorporar esta política a los futuros inventarios, contratos, épicas, issues y criterios de aceptación de la Factory. 7. Revisar su impacto sobre las decisiones pendientes de D/E, especialmente CPX-03, y trasladar la obligación de clasificación al inventario INV-01. 8. Las exclusiones deberán quedar trazadas a evidencia de deprecación u obsolescencia y a las garantías afectadas. 9. El código existente deberá inventariarse antes de eliminarse. No se autoriza ninguna eliminación automática ni refactorización en esta etapa.» Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-03, NO LEGACY BY DEFAULT y Q-X-38): «El principio NO LEGACY BY DEFAULT constituye autorización expresa por categoría para excluir APIs, módulos, mecanismos y configuraciones formalmente deprecados, con evidencia verificable. Para esa categoría no se requiere una nueva autorización individual del Owner por cada elemento. Esta autorización no elimina las exigencias de Q-X-38 sobre evidencia, trazabilidad, preservación de garantías y revisión independiente. Si la obsolescencia no está formalmente acreditada, existe ambigüedad o la exclusión cambia una garantía esencial, se mantiene la autorización individual. No se autoriza eliminar automáticamente código existente. La clasificación e inventario deben preceder cualquier eliminación. Preparar la relación normativa explícita con Q-X-38 en RP-19 y RP-20. No interpretar la antigüedad, comentarios históricos o referencias a retrocompatibilidad como prueba suficiente de deprecación.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, segundo bloque pegado; AUD-03DE-CLOSE/owner-ratification.md §2, bloque OC-FINAL-03. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-100 — Relación de NO LEGACY BY DEFAULT con Q-X-38

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-CLOSE/owner-ratification.md §2, OC-FINAL-03); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-20; Q-X-38 (accepted_with_changes, 2026-12-16, sin cambios)
- **Alternativas:** (a) refina Q-X-38 / (b) autorización por categoría acotada por las exigencias de Q-X-38 / (c) sustituye Q-X-38
- **Recomendación:** (b), declarada por el Owner (OC-FINAL-03); texto literal en owner-decisions.tsv, fila Q-X-100. Lectura del Architect, no texto literal: autorización por categoría para excluir APIs, módulos, mecanismos y configuraciones formalmente deprecados, con evidencia verificable y sin autorización por elemento; OC-FINAL-03 declara que subsisten las exigencias de Q-X-38 sobre evidencia, trazabilidad, preservación de garantías y revisión independiente (el texto histórico registrado de Q-X-38 menciona expresamente la evidencia y la autorización del Owner; las demás exigencias proceden de OC-FINAL-03 y no se atribuyen a ese texto histórico); se mantiene la autorización individual si la obsolescencia no está acreditada, hay ambigüedad o cambia una garantía esencial; no se elimina código automáticamente; clasificación e inventario antes de cualquier eliminación; antigüedad, comentarios históricos y referencias a retrocompatibilidad no bastan como prueba. El texto registrado de Q-X-38 no se edita; la relación normativa es la que fija OC-FINAL-03. RP-19 y RP-20, citados en la instrucción de preparación del literal, son identificadores de la propuesta documental (AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-19 y REG-DE-20), no identificadores del registro.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-03, NO LEGACY BY DEFAULT y Q-X-38): «El principio NO LEGACY BY DEFAULT constituye autorización expresa por categoría para excluir APIs, módulos, mecanismos y configuraciones formalmente deprecados, con evidencia verificable. Para esa categoría no se requiere una nueva autorización individual del Owner por cada elemento. Esta autorización no elimina las exigencias de Q-X-38 sobre evidencia, trazabilidad, preservación de garantías y revisión independiente. Si la obsolescencia no está formalmente acreditada, existe ambigüedad o la exclusión cambia una garantía esencial, se mantiene la autorización individual. No se autoriza eliminar automáticamente código existente. La clasificación e inventario deben preceder cualquier eliminación. Preparar la relación normativa explícita con Q-X-38 en RP-19 y RP-20. No interpretar la antigüedad, comentarios históricos o referencias a retrocompatibilidad como prueba suficiente de deprecación.» Origen: AUD-03DE-CLOSE/owner-ratification.md §2, bloque OC-FINAL-03. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-101 — Disposiciones de proceso

- **Estado:** aceptada
- **Evidencia:** Decisión del Owner del 2026-12-21 (AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 9; AUD-03DE-CLOSE/owner-ratification.md §1, sección 10); AUD-03DE-CLOSE/registry-final-proposal.tsv, REG-DE-21
- **Alternativas:** (a) aceptar con registro de desviaciones y limitaciones / (b) rechazar la evidencia documental
- **Recomendación:** Ratificada por el Owner; texto literal en owner-decisions.tsv, fila Q-X-101. Lectura del Architect, no texto literal: DV-J-01 queda como desviación sin autorización retroactiva; R-19 aceptada con sus límites de independencia; R-16 y R-20 como limitaciones de evidencia; PO-01 sólo resolución documental, el conflicto de memoria sigue abierto y no es normativo; DV-F-01, DV-F-02, DV-F-04 y los ítems de DOJ-15 calificados sin autorización retroactiva; se conservan los ítems FRP y FRL.
- **Filas afectadas:** ninguna fila del inventario (estrategia y planificación)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** Texto literal del Owner (AUD-03DE-JOINT-FINAL, §9 Disposición de proceso): «- DV-J-01 y R-18: registrar el acceso más amplio de lo autorizado como desviación. No se autoriza retroactivamente. - R-19: acepto utilizar la revisión realizada por una sesión distinta y un modelo diferente, reconociendo los límites de independencia por familia de modelos y entorno compartido. - R-16 y R-20: conservar como limitaciones de evidencia. - PO-01: aceptar únicamente la resolución documental acreditada por los paquetes sellados. El conflicto de memoria permanece abierto y no podrá actuar como fuente normativa. No borrar ni alterar el historial de desviaciones.» Texto literal del Owner (AUD-03DE-CLOSE, §10 Disposición de proceso): «Acepto utilizar la evidencia documental disponible para el cierre arquitectónico. Las desviaciones DV-F-01, DV-F-02, DV-F-04 y las heredadas registradas en DOJ-15 quedan calificadas como desviaciones o limitaciones de proceso, según corresponda. Su aceptación para este cierre no constituye autorización retroactiva y no elimina sus registros. Conservar todos los ítems FRP y FRL. No modificar mecanismos de control ni limpiar archivos externos.» Origen: AUD-03DE-JOINT-FINAL/owner-ratification.md §1, sección 9; AUD-03DE-CLOSE/owner-ratification.md §1, sección 10. Texto completo en docs/owner-batch-02.md, sección AUD-03DE (2026-12-21). (Owner (instrucción en la sesión), 2026-12-21)

### Q-X-102 — Subprocesos en tests unitarios para fallos que terminan el proceso

- **Estado:** aceptada
- **Evidencia:** docs/testing-policy.md, secciones 1 (pregunta 1), 2 y 8, y AGENTS.md (Capas de test) excluyen el entorno de los unitarios y no mencionan subprocesos; crates/rakka-actor-typed/src/stack_safety_tests.rs de #911 (a3e6ea2c) usa un proceso hijo y la variable RAKKA_ISOLATED_TEST. Hallazgo mi-4 de la revisión independiente de #911.
- **Alternativas:** (a) excepción cerrada de cinco casos, con once unitarios anteriores en excepción transitoria; texto en docs/testing-policy.md, sección 2, y en inglés en docs/owner-batch-02.md, sección Q-X-102 / (b) sin excepción: esos escenarios pasan a la capa de integración y dejan de poder usar tipos privados del crate / (c) sin subproceso: un fallo termina el binario de tests completo y se pierde el diagnóstico de los demás.
- **Recomendación:** (a). El texto no rige hasta que el Owner lo apruebe y se incorpore a docs/testing-policy.md, su única fuente normativa.
- **Filas afectadas:** ninguna fila del inventario (política de testing)
- **Unidades afectadas:** todas
- **Origen:** classic-foundation
- **Respuesta del Owner:** aceptar: ratifico la excepción de procesos hijo en tests unitarios con el texto íntegro de docs/testing-policy.md, sección 2, y su equivalente en inglés de docs/owner-batch-02.md, sección Q-X-102: cinco casos permanentes, sin un sexto, y una excepción transitoria cerrada de once tests anteriores, que se conservan sin migrar; la migración queda diferida en el backlog. Un KILLED ambiguo por fallo de limpieza se evalúa como UNRESOLVED. (Owner (instrucción en la sesión), 2026-12-25)

