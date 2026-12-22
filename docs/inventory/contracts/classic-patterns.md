# Contratos: classic-patterns (ASK, FSM, RT, CS)

Fuente de verdad: Apache Pekko 1.7.1 (`upstream/pekko`, 9a54d129). Rutas de tests relativas a `upstream/pekko/`. Abreviaturas: `AT` = `actor-tests/src/test/scala/org/apache/pekko`, `AM` = `actor/src/main/scala/org/apache/pekko`, `RC` = `actor/src/main/resources/reference.conf`. Dentro de las secciones, siglas de archivo: `ASKS` = `AM/pattern/AskSupport.scala`, `CBS` = `AM/pattern/CircuitBreaker.scala`, `CBT` = `AT/pattern/CircuitBreakerSpec.scala`, `CBM` = `AT/pattern/CircuitBreakerMTSpec.scala`, `BOS`/`BORS` = `AM/pattern/internal/BackoffOn{Stop,Restart}Supervisor.scala`, `HB` = `AM/pattern/HandleBackoff.scala`, `BST`/`BORT` = `AT/pattern/Backoff{,OnRestart}SupervisorSpec.scala`, `F` = `AM/actor/FSM.scala`, `C` = `AM/actor/CoordinatedShutdown.scala`, `CT` = `AT/actor/CoordinatedShutdownSpec.scala`. Las citas `path:linea` verificadas contra el arbol fijado; las marcadas *no afirmada por spec* se derivan del codigo y proponen una caracterizacion (nunca se presentan como tests originales de Pekko). Convencion de mensajes: las excepciones lanzadas con Scala `require(cond, msg)` (BackoffOptions, CircuitBreaker constructor, RetrySupport, CoordinatedShutdown.addTask/addCancellableTask, `Patterns.retry` Java) llevan el prefijo `requirement failed: ` antes de `msg`; las lanzadas con `throw new IllegalArgumentException(msg)` (AskSupport, PromiseRef, Resizer, OptimalSizeExploringResizer, CoordinatedShutdown.phasesFromConfig/topologicalSort/timeout) no lo llevan. Cierre documental 2026-10-31: auditoria de los bloques y revision de exhaustividad al final del archivo.

## AC-ASK-001.1 - ask / `?` sobre ActorRef: ref temporal PromiseActorRef como sender, Future completado con la primera respuesta

- **Contrato observable**: [contractual por spec] ask envia el mensaje con una referencia temporal como remitente; el Future completa con el primer mensaje que reciba la referencia temporal (valor tal cual). El sender implicito del ask no cambia el remitente visto por el destino: el destino ve la ref temporal.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:336-389,706-748 ; docs/src/main/paradox/actors.md (seccion Ask) ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:34-39
- **Condiciones**: Normal: respuesta antes del timeout. Limites/errores: ver AC-ASK-001.2 y .3. Efecto: al completar la promesa la ref temporal se detiene (ASKS:740-743, `result.future.onComplete { try a.stop() finally f.cancel() }`).
- **Orden / concurrencia / ciclo de vida**: La respuesta se completa desde el hilo del emisor de la respuesta (`!` de la ref temporal es sincrono: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:615-633). Solo la primera respuesta completa; las siguientes van a deadLetters (ver AC-ASK-002).
- **Dependencias**: AC-SYS-017 ; AC-UTIL-001 ; AC-ASK-002
- **Equivalente Rust propuesto**: `async fn ask<M, R>(target: &ActorRef, msg: M, timeout: Duration) -> Result<R, AskError>`; internamente crea una TemporaryReplyRef con tokio::sync::oneshot y la pasa como sender. **Diferencias observables**: En Rust el resultado es tipado (`R`) y el fallo de tipo es un error propio (en Scala `mapTo` falla con ClassCastException); el `sender` implicito se pasa explicito.
- **Aserciones**:
  - A1: ask a un actor eco que responde `sender() ! x` completa con "ping" - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:34-39.
  - A2: El mensaje se entrega con la ref temporal como sender (se deduce de que `sender() ! x` responde) - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:36-38; derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:371-387 (`PromiseActorRef(...).ask(actorRef, message, timeout)` hace `actorRef.tell(message, this)`, actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:689-692).
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-1, Q-X-3, Q-X-4, Q-X-9
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-001.2 - ask: entradas invalidas (timeout <= 0, destinatario no soportado, destinatario ya terminado/deadLetters/EmptyLocalActorRef)

- **Contrato observable**: [contractual por spec] Sin enviar nada (salvo el caso terminado) el Future falla de inmediato: timeout <= 0 -> IllegalArgumentException; ref no InternalActorRef (p. ej. null) -> IllegalArgumentException; ref terminada (deadLetters, EmptyLocalActorRef) -> el mensaje se re-envia a esa ref (queda como dead letter) y el Future falla con AskTimeoutException.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:285-331,371-387 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:41-92
- **Condiciones**: Mensaje de partes: `Message of type [<clase>]` y, solo si el sender no es noSender, ` was sent by [<sender>]` y punto final (ASKS:292-298). `message == null` imprime tipo "unknown".
- **Orden / concurrencia / ciclo de vida**: La validacion es sincrona en la llamada a ask (antes de crear la ref temporal); no hay scheduler involucrado.
- **Dependencias**: AC-ASK-001.1 ; AC-REF-002
- **Equivalente Rust propuesto**: enum `AskError { Timeout{..}, InvalidTimeout{..}, UnsupportedRecipient{..}, RecipientTerminated{..} }` con los mensajes exactos de Pekko en `Display`. **Diferencias observables**: El nombre de clase del mensaje se reemplaza por `std::any::type_name` del mensaje (la plataforma no tiene `getClass.getName`): el texto difiere en ese fragmento (`java.lang.String` vs `alloc::string::String`).
- **Aserciones**:
  - A1: ask a system.deadLetters completa ya (`isCompleted`) con Failure(AskTimeoutException) - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:41-48.
  - A2: ask a EmptyLocalActorRef (`resolveActorRef("/user/unknown")`) completa ya con AskTimeoutException - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:50-59.
  - A3: ask(null: ActorRef, 3.14) falla con IllegalArgumentException y mensaje exacto "Unsupported recipient type, question not sent to [null]. Message of type [java.lang.Double]." - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:61-70.
  - A4: Timeout(0 s) -> IllegalArgumentException "Timeout length must be positive, question not sent to [$echo]. Message of type [java.lang.String]." - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:72-81.
  - A5: Timeout(-1000 s) -> el mismo mensaje exacto - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:83-92.
  - A6: Destinatario ya terminado: el mensaje se envia igualmente a la ref y falla con AskTimeoutException "Recipient [$recipient] had already been terminated. Message of type [...]" (+ " was sent by [$sender]." si hay sender) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:298-330,371-375; *no afirmada por spec* en el texto exacto (el spec solo comprueba el tipo).
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-001.3 - ask: AskTimeoutException al vencer el timeout (target, timeout, sender, clase del mensaje)

- **Contrato observable**: [contractual por spec] Si no hay respuesta en `timeout`, el Future falla con AskTimeoutException cuyo mensaje contiene el destino, el timeout en ms, la clase del mensaje y el sender si lo hay.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:706-748 (scheduleOnce con el texto), actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:39-44 (AskTimeoutException extiende TimeoutException con NoStackTrace) ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:94-126
- **Condiciones**: La tarea de timeout se cancela si la promesa completa antes (ASKS:740-743).
- **Orden / concurrencia / ciclo de vida**: El timeout corre en el scheduler del sistema (`provider.guardian.underlying.system.scheduler`) y completa con `tryComplete`: gana la primera de respuesta/timeout.
- **Dependencias**: AC-ASK-001.1 ; AC-SCH-001
- **Equivalente Rust propuesto**: AskError::Timeout { target: String, timeout: Duration, message_type: &str, sender: Option<String> } con `Display` igual a Pekko. **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: El mensaje contiene el path del destino ("/user/silent") - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:94-101.
  - A2: Contiene el timeout en milisegundos (`timeout.duration.toMillis.toString`, p. ej. "500") - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:103-109.
  - A3: Contiene `sender.toString` cuando se ask con sender implicito - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:111-118.
  - A4: Contiene "[java.lang.Integer" para un mensaje Integer - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:120-126.
  - A5: Texto completo (codigo): "Ask timed out on [<target>] after [<ms> ms]. Message of type [<clase>]( was sent by [<sender>])?. A typical reason for `AskTimeoutException` is that the recipient actor didn't send a reply." - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:725-740; *texto completo no afirmado por spec*.
  - A6 (de AC-UTIL-001 A1, Q-UTIL-29): con un `Timeout` implícito, `echo ? "hallo"` a un actor que no responde falla con AskTimeoutException dentro de testTimeout+leeway - actor-tests/src/test/scala/org/apache/pekko/actor/ActorTimeoutSpec.scala:34-39.
  - A7 (de AC-UTIL-001 A2): lo mismo con el timeout explícito `echo.?("hallo")(testTimeout)`, una FiniteDuration donde se pide un Timeout (util/Timeout.scala:54) - actor-tests/src/test/scala/org/apache/pekko/actor/ActorTimeoutSpec.scala:41-45. El otro consumidor de Timeout, `resolveOne(timeout)`, es de AC-REF-012.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-1, Q-X-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-002 - PromiseActorRef: ciclo de vida, vigilable, path /temp que codifica el nombre del target, respuestas tardias a deadLetters

- **Contrato observable**: [contractual por spec] La ref temporal es un actor ref minimo: tiene path lazy bajo /temp con prefijo = nombre del destino (o el path del selection con "/"->"_" URL-encoded); se puede vigilar (watch) y al completar se detiene y notifica Terminated; tras detenerse conserva un path valido; mensajes posteriores van a deadLetters; stop externo completa el Future con ActorKilledException("Stopped").
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:514-703,706-748 ; actor/src/main/java/org/apache/pekko/pattern/AbstractPromiseActorRef.java (solo offsets Unsafe) ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:227-289
- **Condiciones**: Mensaje null -> InvalidMessageException("Message is null") (ASKS:620). Watch/Unwatch ilegales (watchee != this o watcher == this) escriben "BUG: illegal Watch(...)" por System.err (ASKS:634-646).
- **Orden / concurrencia / ciclo de vida**: Estados atomicos: null -> Registering -> path | Stopped -> StoppedWithPath. El path se materializa y registra solo al consultarlo (serializacion, toString, equals, hashCode). Watch sobre ref ya detenida: el watcher recibe DeathWatchNotification de inmediato (ASKS:634-640).
- **Dependencias**: AC-SYS-017 ; AC-DW-001 ; AC-PATH-001
- **Equivalente Rust propuesto**: TemporaryReplyRef { state: AtomicU8/enum {Fresh, Registering, Registered(path), Stopped, StoppedWithPath(path)}, watched_by: Mutex<Vec<ActorRef>>, promise: oneshot::Sender } **Diferencias observables**: Sin Unsafe: AtomicPtr/Mutex. El registro lazy del path es una optimizacion observable solo por toString/equals; se puede registrar de forma perezosa igual.
- **Aserciones**:
  - A1: Watch sobre la ref temporal + enviar "complete" -> Future completa con "complete" y se recibe Terminated en <=1 s - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:227-246.
  - A2: El nombre de la ref temporal empieza por el nombre del destino ("myName"); para ActorSelection empieza por "_user_myName" - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:248-266.
  - A3: Tras completar, `promiseActorRef.path.toString` contiene "pathPrefix" (path valido aun detenido) - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:268-289.
  - A4: Mensaje posterior al stop -> `deadLetters ! DeadLetter(message, sender, this)` - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:615-620; *no afirmada por spec* (si por AskSpec:138-151 indirectamente).
  - A5: Segunda respuesta con la promesa ya completa -> `deadLetters ! message` - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:628-630; *no afirmada por spec*.
  - A6: stop() completa la promesa con Failure(ActorKilledException("Stopped")) y notifica DeathWatchNotification a cada watcher - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:654-681,711; *no afirmada por spec*.
  - A7: Un prefijo con "/" lanza IllegalArgumentException "refPathPrefix must not contain slash, was: <prefijo>" - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:722-723; *no afirmada por spec*.
- **Oraculo**: oraculo: jshell puede obtener el path de la ref temporal (nombre) y confirmar Terminated; no aplica a la maquina de estados interna.
- **Decisiones**: Q-ASK-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-003 - ask sobre ActorSelection y respuestas dirigidas via selection

- **Contrato observable**: [contractual por spec] ask sobre ActorSelection funciona como sobre un ref (la respuesta puede ser ActorIdentity). Una respuesta enviada via `actorSelection(sender().path)` llega; selecciones con `*`, `..` o hijos inexistentes de la ref temporal no resuelven: el Future termina con AskTimeoutException y el mensaje queda como DeadLetter.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:432-470,472-511 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:128-225
- **Condiciones**: Timeout <= 0 -> IllegalArgumentException como en ask de ref (ASKS:458-460). Ancla no InternalActorRef -> IllegalArgumentException "Unsupported recipient type..." (ASKS:468).
- **Orden / concurrencia / ciclo de vida**: Igual que AC-ASK-002; la resolucion de selection es asincrona (mensaje ActorSelectionMessage).
- **Dependencias**: AC-REF-011 ; AC-ASK-002
- **Equivalente Rust propuesto**: ask_selection(selection, msg, timeout) reutilizando el mismo ReplyRef que ask; prefijo = `urlencode(path_string.replace("/", "_"))`. **Diferencias observables**: El mensaje muerto se observa como dead letter de ActorSelectionMessage; en Rust el tipo exacto debe conservarse si se publica en el EventStream (Q-X-6).
- **Aserciones**:
  - A1: (system.actorSelection("/user/select-echo") ? Identify(None)) -> ActorIdentity con ref == echo - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:128-136.
  - A2: Responder con `context.actorSelection(sender().path) ! x` llega y no genera DeadLetter (200 ms sin dead letters) - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:138-151.
  - A3: actorSelection("/temp/*") ! x -> AskTimeoutException y se recibe un DeadLetter - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:153-167.
  - A4: `parent / ".." / "temp" / name` -> AskTimeoutException y DeadLetter - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:169-188.
  - A5: Seleccion de hijo inexistente (`parent / "missing"`) -> AskTimeoutException y DeadLetter - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:190-207.
  - A6: Responder a `sender().path / "missing"` -> AskTimeoutException; el DeadLetter lleva ActorSelectionMessage("hi", Vector(SelectChildName("missing")), false) (aserto en :222 dentro del intercept) - actor-tests/src/test/scala/org/apache/pekko/pattern/AskSpec.scala:209-225.
- **Oraculo**: oraculo: viable para "*" y ".." con pekko-actor oficial (observando DeadLetter).
- **Decisiones**: Q-ASK-1, Q-X-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-004 - Ask explicito (fabrica de mensaje que recibe replyTo)

- **Contrato observable**: [contractual por spec] Variante `ask(ref, replyTo => Msg)`: la fabrica recibe la ref temporal como destinatario de respuesta; `messageClassName` de la ref se fija con la clase del mensaje producido. Soporta ActorSelection.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:390-430,472-511 ; actor/src/main/scala/org/apache/pekko/pattern/extended/package.scala ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/extended/ExplicitAskSpec.scala:33-59
- **Condiciones**: timeout <= 0: la fabrica se invoca con deadLetters solo para construir el texto del error.
- **Orden / concurrencia / ciclo de vida**: La fabrica se invoca una vez, en el hilo del llamador, antes del envio.
- **Dependencias**: AC-ASK-001.1
- **Equivalente Rust propuesto**: `ask_with(target, |reply_to: ActorRef| Msg { reply_to }, timeout)` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: target ? (respondTo => Request(respondTo)) completa con Response(target) - actor-tests/src/test/scala/org/apache/pekko/pattern/extended/ExplicitAskSpec.scala:33-44.
  - A2: Lo mismo sobre ActorSelection - actor-tests/src/test/scala/org/apache/pekko/pattern/extended/ExplicitAskSpec.scala:46-59.
  - A3: Destinatario terminado: la fabrica recibe deadLetters, el mensaje se envia y falla con AskTimeoutException - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:402-406; *no afirmada por spec*.
  - A4: Sin InternalActorRef y sender == null -> IllegalArgumentException "No recipient for the reply was provided, question not sent to [<ref>]." - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:417-420; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell) para el caso feliz.
- **Decisiones**: Q-ASK-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-005 - StatusReply (Success/Error/Ack) y askWithStatus

- **Contrato observable**: [contractual por spec] StatusReply<T> es Success(valor) o Error(excepcion); Ack = Success(Done); Error(String) crea ErrorMessage (RuntimeException sin stacktrace cuyo toString es el texto). askWithStatus hace ask y aplana: Success->valor, Error->fallo con la excepcion. null no es Success ni Error.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/StatusReply.scala:39-254 ; actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:344-359 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/StatusReplySpec.scala:31,39,46,53,60,71-148,153,161,169
- **Condiciones**: ErrorMessage es case class con igualdad por texto (los tests comparan con ===).
- **Orden / concurrencia / ciclo de vida**: n/a: valores inmutables.
- **Dependencias**: AC-ASK-001.1 ; AC-UTIL-001
- **Equivalente Rust propuesto**: `enum StatusReply<T> { Success(T), Error(Box<dyn Error + Send + Sync>) }` + `StatusReply::ack()` + `ask_with_status` **Diferencias observables**: Error ya no es `Throwable`: ErrorMessage debe seguir comparandose por texto.
- **Aserciones**:
  - A1: Patron Success(text) distingue tipos y ack coincide con StatusReply.Ack - actor-tests/src/test/scala/org/apache/pekko/pattern/StatusReplySpec.scala:31-45.
  - A2: null no empareja ni Success ni Error - actor-tests/src/test/scala/org/apache/pekko/pattern/StatusReplySpec.scala:46-52.
  - A3: Error(String) y Error(Throwable) empareja Error - actor-tests/src/test/scala/org/apache/pekko/pattern/StatusReplySpec.scala:53-65.
  - A4: flattenStatusFuture: Success("woho")->"woho"; Ack->Done; Error("boo")->falla con ErrorMessage("boo"); Error(TestException("boo"))->falla con esa excepcion - actor-tests/src/test/scala/org/apache/pekko/pattern/StatusReplySpec.scala:71-148.
  - A5: askWithStatus desenvuelve Success - actor-tests/src/test/scala/org/apache/pekko/pattern/StatusReplySpec.scala:153-159; Error con mensaje -> ErrorMessage("boho") - :90-96; Error con excepcion -> esa excepcion - :98-104.
  - A6: StatusReply(null) lanza InvalidMessageException("[null] is not an allowed status"); getError sobre exito lanza IllegalArgumentException("Expected reply to be a failure, but was a success"); toString "Success(x)"/"Error(msg)" - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/StatusReply.scala:39-72; *no afirmada por spec*.
  - A7: Respuesta que no es StatusReply: el `mapTo[StatusReply[Any]]` falla con ClassCastException - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala:355-357; *no afirmada por spec*.
  - A8: API Java: `StatusReply.success("woho")` -> isSuccess, !isError, `getValue == "woho"` y `getError()` lanza `IllegalArgumentException` (esta parte de A6 SI esta afirmada: actor-tests/src/test/java/org/apache/pekko/pattern/StatusReplyTest.java:36-45, solo el tipo, no el mensaje); `StatusReply.error("boho")` -> `getError().getMessage == "boho"` y `getValue()` lanza `StatusReply.ErrorMessage` (:52-62); `error(new TestException("boho"))` -> `getValue()` lanza la excepcion original (:64-74); `Patterns.askWithStatus` Java devuelve el valor (:76-87), `ErrorMessage` con causa de clase `StatusReply.ErrorMessage` y mensaje "boho" (:89-102) y la excepcion original (`TestException`) (:104-116) - actor-tests/src/test/java/org/apache/pekko/pattern/StatusReplyTest.java:36-111.
- **Oraculo**: oraculo: viable para flattenStatusFuture via askWithStatus (jshell).
- **Decisiones**: Q-X-9 (Done), Q-ASK-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-006 - pipeTo / pipeToSelection (Future y CompletionStage) y Status.Failure

- **Contrato observable**: [contractual por spec] pipeTo envia el valor del Future al destino con el sender dado; si el Future falla envia Status.Failure(causa). Devuelve el mismo Future (andThen). Version CompletionStage: no envia si el valor es null.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/PipeToSupport.scala:28-122 ; actor/src/main/scala/org/apache/pekko/actor/Actor.scala (Status.Success/Failure) ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/PipeToSpec.scala:29,35,41,49,55,66,73,80,89,96
- **Condiciones**: El envio ocurre en el hilo que completa el Future (andThen sobre el ExecutionContext dado).
- **Orden / concurrencia / ciclo de vida**: Envio posterior a la completion; sin garantia entre dos pipeTo distintos.
- **Dependencias**: AC-REF-002 ; AC-ASK-002
- **Equivalente Rust propuesto**: `fn pipe_to<T>(fut: impl Future<Output=Result<T,E>>, target: ActorRef, sender: Option<ActorRef>)` que hace spawn en el runtime **Diferencias observables**: Un Future que falla en Rust es `Err(E)`; Status.Failure(e) debe envolver ese error (Q-X-5).
- **Aserciones**:
  - A1: Future(42).pipeTo(p.ref) -> p recibe 42 - actor-tests/src/test/scala/org/apache/pekko/pattern/PipeToSpec.scala:29-33.
  - A2: Future.failed(new Exception("failed")) -> p recibe Status.Failure con causa de mensaje "failed" - actor-tests/src/test/scala/org/apache/pekko/pattern/PipeToSpec.scala:35-39.
  - A3: Con sender implicito s, `p.lastSender == s` - actor-tests/src/test/scala/org/apache/pekko/pattern/PipeToSpec.scala:41-47.
  - A4: Idem para pipeToSelection (valor, fallo, sender) - actor-tests/src/test/scala/org/apache/pekko/pattern/PipeToSpec.scala:66-87; y formas Java `pipe(f) to ref` / `.to(ref, sender)` - :49-64,89-104.
  - A5: CompletionStage con valor null no envia nada; con excepcion envia Status.Failure(ex) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/PipeToSupport.scala:57-62; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell) para valor/fallo.
- **Decisiones**: Q-X-4, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-007 - gracefulStop

- **Contrato observable**: [contractual por spec] Vigila el actor, le envia stopMessage (default PoisonPill) y completa true cuando llega su Terminated; si ya estaba muerto completa; si no termina dentro del timeout el Future falla con AskTimeoutException (y se desvigila).
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/GracefulStopSupport.scala:25-70 ; docs/src/main/paradox/actors.md (Graceful stop) ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:39-57
- **Condiciones**: La ref de espera es una PromiseActorRef con el timeout dado (se reusa su AskTimeoutException).
- **Orden / concurrencia / ciclo de vida**: Orden: Watch (mensaje de sistema) antes del stopMessage.
- **Dependencias**: AC-DW-001 ; AC-ASK-002
- **Equivalente Rust propuesto**: `async fn graceful_stop(target: &ActorRef, timeout: Duration, stop: impl Into<Msg>) -> Result<bool, AskError>` **Diferencias observables**: El tipo `Boolean` se mantiene; el error de timeout es AskError::Timeout.
- **Aserciones**:
  - A1: gracefulStop(target, 5 s) -> true - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:39-43.
  - A2: Sobre un actor ya terminado el Future completa (no cuelga) - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:45-49.
  - A3: Actor que no termina en 500 ms -> falla con AskTimeoutException - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:51-57.
  - A4: Si el resultado no es Terminated del mismo path o falla, se envia Unwatch(target, ref) antes de devolver false/propagar - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/GracefulStopSupport.scala:65-68; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell) para true/AskTimeoutException.
- **Decisiones**: Q-ASK-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-008 - after / timeout (FutureTimeoutSupport)

- **Contrato observable**: [contractual por spec] after(d)(f): evalua f tras d con el scheduler (si d < 1 se evalua de inmediato; excepcion al evaluar -> Future fallido). timeout(d)(f): evalua f ya; si no completo al vencer d falla con TimeoutException("Timeout of <d> expired") y cancela un CompletableFuture subyacente.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/FutureTimeoutSupport.scala:25-152 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:60-94
- **Condiciones**: after con duracion no finita se programa igual (scheduler); timeout no vuelve a evaluar f.
- **Orden / concurrencia / ciclo de vida**: El callback de timeout corre en el scheduler; el cancel del timer ocurre en el hilo que completa f (parasitic).
- **Dependencias**: AC-SCH-001
- **Equivalente Rust propuesto**: `async fn after<T>(d, fut)`/`timeout(d, fut)` sobre tokio::time **Diferencias observables**: Las variantes CompletionStage (afterCompletionStage/timeoutCompletionStage) son Java API (ver AC-ASK-017).
- **Aserciones**:
  - A1: after(1 s)(Future.successful(5)) completa con 5 - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:60-67.
  - A2: after(1 s)(Future.failed(IllegalStateException("Mexico"))) falla con ese mensaje - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:69-76.
  - A3: timeout(100 ms)(Future.successful(5)) -> 5; failed("ABC") -> falla con "ABC" - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:79-89.
  - A4: timeout(100 ms)(Future.never) -> TimeoutException - actor-tests/src/test/scala/org/apache/pekko/pattern/PatternSpec.scala:91-94.
  - A5: Texto exacto "Timeout of <duration> expired" y rama d < 1 evaluada inline - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/FutureTimeoutSupport.scala:50-52,109; *no afirmada por spec*.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-009.1 - retry: conteo de intentos, excepciones lanzadas como fallos, agotamiento

- **Contrato observable**: [contractual por spec] retry(attempt, attempts) invoca attempt hasta 1 + attempts veces (la ultima ejecucion se devuelve tal cual); exito corta; una excepcion lanzada por attempt cuenta como Future fallido; con attempts = 0 se hace un solo intento.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:30-50,342-397 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:30-95,142-187
- **Condiciones**: `attempt` devuelve null (Future null) -> se devuelve null tal cual (RS:384-385).
- **Orden / concurrencia / ciclo de vida**: Los intentos son secuenciales: el siguiente solo tras completar (y esperar el delay) el anterior.
- **Dependencias**: AC-SCH-001
- **Equivalente Rust propuesto**: `async fn retry<T,E>(attempt: impl FnMut() -> Fut, attempts: u32, policy) -> Result<T,E>`; excepciones lanzadas = panic capturado (Q-X-5) **Diferencias observables**: Future null no existe en Rust; las validaciones de require pasan a tipos (usize no negativo) y mantienen mensajes solo si se exponen via config.
- **Aserciones**:
  - A1: Exito inmediato: devuelve 5 sin demora - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:30-36; un exito se ejecuta una sola vez - :38-52.
  - A2: Fallos permanentes con attempts=5 -> error "Mexico" - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:54-60.
  - A3: Exito tras 5 fallos con attempts=10 -> 5 - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:62-77.
  - A4: Con attempts=5 y exito en el 11o: falla con mensaje "6" y failCount == 6 (1 + 5 intentos) - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:79-95.
  - A5: attempts=0: un solo intento, en exito devuelve 1 y contador 1; en fallo devuelve "1" con contador 1 - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:142-170.
  - A6: Excepcion lanzada por attempt tratada como fallo y reintentada - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:172-187.
  - A7: Validaciones: require "Parameter attempt should not be null.", "Parameter maxAttempts must >= 0.", "Parameter delayFunction should not be null.", "Parameter attempted must >= 0." (IllegalArgumentException) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:377-380; *no afirmada por spec*.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-009.2 - retry: demora fija, funcion de demora y backoff exponencial (calculateDelay)

- **Contrato observable**: [contractual por spec] Variantes: delay fijo, delayFunction(attempted)->Option[Duration] (None o duracion < 1 = sin espera), y backoff minBackoff/maxBackoff/randomFactor con delay = min(maxBackoff, minBackoff*2^n) * (1 + rand*randomFactor).
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:115-215,287-292,342-415 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:97-140 ; actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:272-290
- **Condiciones**: calculateDelay: overflow o no finito -> maxBackoff (RS:410-414). random = ThreadLocalRandom.
- **Orden / concurrencia / ciclo de vida**: delay(n) se pide con n = intentos ya hechos + 1 (RS:363-370).
- **Dependencias**: AC-SCH-001
- **Equivalente Rust propuesto**: enum `RetryDelay { None, Fixed(Duration), Func(Box<dyn Fn(u32)->Option<Duration>>), Backoff{min,max,random_factor} }` **Diferencias observables**: Con randomFactor > 0 el resultado es aleatorio: comparar con tolerancia/semilla; la formula debe coincidir exactamente con randomFactor = 0.
- **Aserciones**:
  - A1: Con delayFunction `attempted => Some(100ms*attempted)`, attempts=5: el ultimo `attempted` observado es 5, error "6" - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:97-118.
  - A2: 1000 reintentos sin delay completan en < 100 ms (rama sin scheduler) - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:120-140.
  - A3: calculateDelay: (0,0m,0m,0)->0m; (0,5m,7m,0)->5m; (2,5s,7s,0)->7s; (2,5s,7d,0)->20s; (29,5m,10m,0)->10m; (29,10000d,10000d,0)->10000d; (Int.MaxValue,10000d,10000d,0)->10000d - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:272-290.
  - A4: Validaciones de backoff: minBackoff no null, "Parameter minBackoff must be > 0", "Parameter maxBackoff must be >= minBackoff", "randomFactor must be between 0.0 and 1.0" - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:179-183; *no afirmada por spec*.
  - A5: delayFunction que devuelve null -> Future fallido con IllegalArgumentException "The delayFunction of retry should not return null." - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:373-374; *no afirmada por spec*.
- **Oraculo**: oraculo: `RetrySupport.calculateDelay` es `public` en `object RetrySupport` (RS:404): comparable via jshell con randomFactor = 0.
- **Decisiones**: Q-X-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-009.3 - retry: predicado shouldRetry (por valor y por excepcion)

- **Contrato observable**: [contractual por spec] retry(attempt, shouldRetry(value, exception), ...) reintenta ademas cuando el valor exitoso cumple el predicado; por defecto solo reintenta si hay excepcion. Si shouldRetry devuelve false ante una excepcion, se devuelve ese fallo sin reintentar. Solo excepciones NonFatal se reintentan.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:80-84,172-189,252-259,334-339,343,387-391 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:189-218
- **Condiciones**: retryOnException = (_, e) => e != null.
- **Orden / concurrencia / ciclo de vida**: Predicado evaluado en el hilo del ExecutionContext que completa el attempt.
- **Dependencias**: AC-ASK-009.1
- **Equivalente Rust propuesto**: parametro `should_retry: Fn(&Result<T,E>) -> bool` con defecto `result.is_err()` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: retry(.., (t,_) => t < 5, 10, 100 ms) con contador creciente devuelve 5 - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:189-200.
  - A2: Predicado `!e.isInstanceOf[IllegalArgumentException]` ante IllegalArgumentException: falla y el contador queda en 1 - actor-tests/src/test/scala/org/apache/pekko/pattern/RetrySpec.scala:202-218.
  - A3: Con intentos agotados y valor aun "reintentable" se devuelve el resultado de la ultima ejecucion (rama `else tryAttempt()`) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/RetrySupport.scala:394-396; *no afirmada por spec*.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-010 - PromiseRef / FutureRef

- **Contrato observable**: [contractual por spec] PromiseRef(timeout) crea una ref cuya primera mensaje completa una promesa (sobre una PromiseActorRef con timeout); mensajes posteriores van a deadLetters; FutureRef es la vista de solo lectura; timeout no positivo -> IllegalArgumentException.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/PromiseRef.scala:26-174 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/PromiseRefSpec.scala:37-82
- **Condiciones**: AskPromiseRef usa target "unknown", prefijo "deadLetters" y sender deadLetters (PromiseRef.scala:167-168).
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-ASK-002
- **Equivalente Rust propuesto**: `PromiseRef<T> { reference: ActorRef, future: impl Future }` y `FutureRef<T>` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Un destino responde `replyTo ! Response` y promiseRef.future completa con Response - actor-tests/src/test/scala/org/apache/pekko/pattern/PromiseRefSpec.scala:37-46.
  - A2: PromiseRef(-5.seconds) lanza IllegalArgumentException - actor-tests/src/test/scala/org/apache/pekko/pattern/PromiseRefSpec.scala:48-52.
  - A3: Solo recibe un mensaje: el segundo (SecondMessage) llega como DeadLetter - actor-tests/src/test/scala/org/apache/pekko/pattern/PromiseRefSpec.scala:54-65.
  - A4: PromiseRef.wrap(alice, promise) (private[pekko]) permite completar una promesa existente - actor-tests/src/test/scala/org/apache/pekko/pattern/PromiseRefSpec.scala:67-82.
  - A5: Mensaje del error: "Timeout length must not be negative, was: <timeout>" tambien para timeout = 0 (condicion `length > 0`) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/PromiseRef.scala:166-172; *no afirmada por spec* (discrepancia texto/condicion: Q-ASK-2).
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-011.1 - CircuitBreaker: maquina de estados Closed/Open/HalfOpen, conteo de fallos, CircuitBreakerOpenException

- **Contrato observable**: [contractual por spec] Closed cuenta fallos consecutivos (un exito reinicia a 0) y pasa a Open al llegar a maxFailures; Open falla rapido con CircuitBreakerOpenException(remainingDuration) hasta resetTimeout; tras resetTimeout pasa a HalfOpen, que deja pasar UNA llamada: exito -> Closed, fallo -> Open; el resto de llamadas en HalfOpen falla con CircuitBreakerOpenException(0).
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:651-667,723-725,887-1088 ; actor/src/main/scala/org/apache/pekko/pattern/package.scala ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:137-194,197-321,323-463,465-529,531-646 ; actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerMTSpec.scala:66-118
- **Condiciones**: Transiciones solo si el CAS de estado tiene exito (CBS:700-704); Open->HalfOpen programada con scheduler al entrar en Open.
- **Orden / concurrencia / ciclo de vida**: Cada transicion notifica sus listeners en el ExecutionContext del breaker (executor.execute), no en linea; el orden relativo entre listeners de distinto evento no esta garantizado.
- **Dependencias**: AC-SCH-001 ; ext: tokio::time / scheduler (AC-SCH-001)
- **Equivalente Rust propuesto**: `struct CircuitBreaker` con `enum State { Closed(AtomicU32), HalfOpen(AtomicBool), Open(AtomicI64 instant) }` y transiciones por CAS **Diferencias observables**: currentFailureCount, isOpen, isHalfOpen, isClosed son "power API" (CBS:512-530) y se exponen igual.
- **Aserciones**:
  - A1: Sync/open: llamada antes del resetTimeout lanza CircuitBreakerOpenException con 0 < remainingDuration <= resetTimeout - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:137-147.
  - A2: Open pasa a HalfOpen al vencer resetTimeout (onHalfOpen) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:149-153,171-175.
  - A3: succeed()/fail() en Open no cambian el estado (sigue Open) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:155-169.
  - A4: HalfOpen: una llamada exitosa cierra (onClose) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:197-203; una llamada que lanza reabre (onOpen) - :217-224; fail() reabre - :237-244; succeed() cierra - :246-252.
  - A5: HalfOpen: mientras la unica llamada esta en curso, otra llamada falla con CircuitBreakerOpenException y dispara onCallBreakerOpen - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:300-310.
  - A6: Closed: llamada exitosa devuelve el valor - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:324-327; fallo incrementa `currentFailureCount` y abre con maxFailures=1 - :328-334; exito reinicia el conteo - :356-366; fail() incrementa - :348-354; succeed() reinicia - :392-402.
  - A7: Concurrencia: 100 llamadas en Closed sin errores -> todas "succeed" - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerMTSpec.scala:66-71; Open -> todas CBO - :72-79; HalfOpen -> solo algunas pasan ("succeed" y "CBO") - :81-95; tras cerrar todas "succeed" - :97-117.
  - A8: Mensaje por defecto de la excepcion: "Circuit Breaker is open; calls are failing fast"; sin stacktrace (NoStackTrace) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:1082-1088; *no afirmada por spec*.
  - A9: remainingDuration en Open = max(0, currentResetTimeout - (nanoTime - openedAt)) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:1025-1032; *no afirmada por spec* en el valor, solo en > 0 y <= reset.
- **Oraculo**: oraculo: jshell con pekko-actor oficial permite secuencias deterministas (maxFailures=1, resets cortos); comparar estados y tipos de excepcion, no tiempos.
- **Decisiones**: Q-ASK-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-011.2 - CircuitBreaker: callTimeout (TimeoutException y fallo contado)

- **Contrato observable**: [contractual por spec] Si la llamada no completa en callTimeout el Future falla con TimeoutException("Circuit Breaker Timed out.") (sin stacktrace), se cuenta como fallo y se dispara onCallTimeout; un callTimeout de Duration.Zero desactiva el timeout.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:727,804-855 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:286-298,405-425,437-445,612-624,707-723,734-742
- **Condiciones**: La excepcion de timeout es un unico `val timeoutEx` compartido (CBS:782).
- **Orden / concurrencia / ciclo de vida**: El timer se cancela cuando la llamada completa primero; gana la primera de {resultado, timeout} con tryComplete/tryFailure.
- **Dependencias**: AC-ASK-011.1
- **Equivalente Rust propuesto**: tokio::time::timeout alrededor del futuro de la llamada; error `CircuitBreakerError::CallTimeout` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Sync closed: llamada de 200 ms con callTimeout 50 ms lanza TimeoutException y currentFailureCount == 1 - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:405-413.
  - A2: El conteo de fallo se incrementa en el momento del timeout, antes de que termine la llamada - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:415-425.
  - A3: HalfOpen + timeout dispara onCallTimeout con 0 < tiempo < 2*callTimeout - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:286-298.
  - A4: Async closed: incrementa failure count en callTimeout (=1) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:707-723; onCallTimeout - :733-741.
  - A5: Con callTimeout == Duration.Zero se usa otra rama que IGNORA defineFailureFn (cualquier Failure cuenta) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:810-822; *no afirmada por spec* (Q-ASK-4).
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-011.3 - CircuitBreaker: constructores, validaciones, backoff exponencial de resetTimeout, maxResetTimeout, randomFactor

- **Contrato observable**: [contractual por spec] Cada vez que reabre, resetTimeout se multiplica por exponentialBackoffFactor (y por 1 + rand*randomFactor) hasta maxResetTimeout; al cerrar vuelve al resetTimeout inicial. Defaults de los constructores cortos: maxResetTimeout = 36500 dias, factor 1.0, randomFactor 0.0.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:127-255,1007-1074 ; actor/src/main/resources/reference.conf:1454-1495 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:81-83,481-501
- **Condiciones**: No hay validacion de maxFailures/callTimeout/resetTimeout en el constructor.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-ASK-011.1
- **Equivalente Rust propuesto**: `CircuitBreakerConfig { max_failures, call_timeout, reset_timeout, max_reset_timeout, exponential_backoff, random_factor }` **Diferencias observables**: La comparacion `nextResetTimeout < maxResetTimeout` conserva el reset actual cuando el siguiente alcanzaria o superaria el maximo (no lo satura al maximo).
- **Aserciones**:
  - A1: Con factor 5 (nonOneFactorCb: maxFailures=1, call 2000 ms, reset 1000 ms, max 1 dia, factor 5, random 0): la segunda apertura informa remainingDuration mayor que la primera - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:481-501.
  - A2: require "exponentialBackoffFactor must be >= 1.0" y "randomFactor must be between 0.0 and 1.0" (IllegalArgumentException) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:145-146; *no afirmada por spec*.
  - A3: nextResetTimeout = currentResetTimeout * factor * (1 + rand*randomFactor); solo se actualiza si < maxResetTimeout - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:1052-1065; *no afirmada por spec*.
  - A4: Closed._enter restablece resetTimeout inicial y el conteo a 0 - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:911-937; *no afirmada por spec*.
  - A5: withExponentialBackoff(max) y withRandomFactor(f) devuelven un nuevo breaker con esos parametros - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:217-255; *no afirmada por spec*.
  - A6: Defaults reference.conf: max-failures=10, call-timeout=10s, reset-timeout=15s, max-reset-timeout=36500d, exponential-backoff=1.0, random-factor=0.0, exception-allowlist=[] - actor/src/main/resources/reference.conf:1464-1493.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-011.4 - CircuitBreaker: callbacks (onOpen/onClose/onHalfOpen/onCallSuccess/onCallFailure/onCallTimeout/onCallBreakerOpen), succeed()/fail(), API sync

- **Contrato observable**: [contractual por spec] Listeners por evento (varios, en CopyOnWriteArrayList); onCall* reciben la latencia en nanosegundos; onCallBreakerOpen se invoca en cada llamada rechazada; succeed()/fail() marcan manualmente exito/fallo; withSyncCircuitBreaker bloquea (Await, callTimeout) y relanza la excepcion del cuerpo.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:319-487,496-651,674-745 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:38-76,171-194,255-284,427-463,503-529,581-646,724-760
- **Condiciones**: Telemetria (si no es Noop) se registra como listeners adicionales en el constructor (CBS:792-800).
- **Orden / concurrencia / ciclo de vida**: Listeners ejecutados via executor, no sincronicamente: los specs usan latches. Orden de listeners del mismo evento = orden de registro (CopyOnWriteArrayList).
- **Dependencias**: AC-ASK-011.1
- **Equivalente Rust propuesto**: trait/closures `on_open(Fn())`... y `with_circuit_breaker(fut)`; la variante sync = `block_on` documentado como bloqueante o se omite (Q-ASK-5) **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: onCallBreakerOpen se invoca en llamada rechazada - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:177-183.
  - A2: onCallFailure ante excepcion con 0 < t < resetTimeout - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:185-193.
  - A3: onCallSuccess en HalfOpen con 0 < t < shortResetTimeout - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:255-267; onCallFailure en HalfOpen - :268-283.
  - A4: onCallSuccess/onCallFailure/onCallTimeout/onOpen en estado Closed - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:427-463 ; async - :723-759.
  - A5: Un resultado exitoso que defineFailureFn marca fallo dispara solo callFails (no onCallFailure ni onCallSuccess) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:828-835; *no afirmada por spec*.
  - A6: Con excepcion permitida (allowlist) no se dispara onCallFailure - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:848-850; *no afirmada por spec*.
  - A7: withSyncCircuitBreaker: `Await.result(withCircuitBreaker(Try Future.successful(body)), callTimeout)` - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:409-415; *no afirmada por spec*.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-5, Q-ASK-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-011.5 - CircuitBreaker: API Java (CompletionStage, defineFailureFn con Optional) y regresion de concurrencia #17415

- **Contrato observable**: [contractual por spec] (a) API Java: `callWithCircuitBreakerCS(Callable<CompletionStage<T>>)` y `callWithCircuitBreakerCS(body, BiFunction<Optional<T>, Optional<Throwable>, Boolean> defineFailureFn)` envuelven el `CompletionStage` en un `Future`, delegan en `callWithCircuitBreaker` y devuelven un `CompletionStage`; el `defineFailureFn` Java recibe `Optional.of(valor)` o `Optional.of(excepcion)` y devuelve `true` si el resultado debe contarse como FALLO. (b) Regresion #17415: bajo carga concurrente (tres actores, 1001 trabajos cada uno de duracion aleatoria 0-300 ms sobre un breaker con maxFailures=5, callTimeout=200 ms, resetTimeout=200 s) las unicas salidas posibles de `withCircuitBreaker` son exito, `TimeoutException` y `CircuitBreakerOpenException`: ningun fallo inesperado (`failCount == 0`).
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:355-384 (`callWithCircuitBreakerCS`) ; actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:142-205 (constructores Java con `ExecutionContext` y `java.time.Duration`) ; actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:643 (`currentFailureCount = Closed.get`, `private[pekko]`) ; tests: actor-tests/src/test/java/org/apache/pekko/pattern/CircuitBreakerTest.java:40-74 ; actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerStressSpec.scala:35-96
- **Precondiciones**: ejecutor y scheduler del sistema; para el constructor Java `new CircuitBreaker(executor, scheduler, maxFailures, callTimeout, resetTimeout)` (CircuitBreaker.scala:187-201, ojo: `callTimeout` antes que `resetTimeout`).
- **Comportamiento**: ver AC-ASK-011.1 (estados), 011.2 (timeout) y 012 (defineFailureFn). `callWithCircuitBreakerCS` no anade semantica: convierte `CompletionStage` <-> `Future` con `asScala`/`asJava`.
- **Errores**: los de AC-ASK-011.1/.2 (`CircuitBreakerOpenException`, `TimeoutException`); una excepcion del `Callable` se propaga como en `withCircuitBreaker`.
- **Orden / concurrencia**: el estado del breaker se actualiza con CAS (`AtomicInteger`/`AtomicLong` en cada estado); las transiciones concurrentes Closed->Open->HalfOpen no pueden dejar llamadas con fallo distinto de los tres tipos anteriores.
- **Dependencias**: AC-ASK-011.1 ; AC-ASK-011.2 ; AC-ASK-012 ; AC-ASK-017
- **Equivalente Rust propuesto**: la API Java (`CompletionStage`/`Optional`/`BiFunction`) no se porta (cubierta por la API async unica de AC-ASK-011.1/012; Q-ASK-9 la propone excluida como fachada); la regresion #17415 SI es un test de concurrencia a portar: N tareas tokio compartiendo `Arc<CircuitBreaker>` con trabajos de duracion aleatoria. Viabilidad: alta. Paridad: el resultado observable (clasificacion de las salidas en exito/timeout/abierto, y ausencia de otras) se conserva; la duracion total (3 s de espera en el original) se sustituye por la finalizacion de todos los trabajos con reloj pausado de tokio.
- **Aserciones**:
  - A1: `callWithCircuitBreakerCS(() -> completedFuture("hello"))` devuelve "hello" - actor-tests/src/test/java/org/apache/pekko/pattern/CircuitBreakerTest.java:40-54.
  - A2: Con `defineFailureFn = (result, err) -> result.isPresent() && result.get().equals("hello")` la llamada devuelve igualmente "hello" pero `breaker.currentFailureCount() == 1` (el exito marcado como fallo cuenta como fallo) - actor-tests/src/test/java/org/apache/pekko/pattern/CircuitBreakerTest.java:56-74.
  - A3: Bajo carga (3 actores x 1001 trabajos; breaker maxFailures=5, callTimeout=200 ms, resetTimeout=200 s) tras 3 s ningun actor registra un fallo distinto de `JobDone`/`TimeoutException`/`CircuitBreakerOpenException` (`failCount == 0`) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerStressSpec.scala:78-95 (actor en :35-70).
  - A4: Los contadores `doneCount`/`timeoutCount`/`circCount` no se afirman (solo `failCount`) - *no afirmada por spec*; caracterizacion propuesta: `done + timeout + circ + fail == trabajos terminados` y `circ > 0` (el breaker se abre con 5 timeouts y resetTimeout=200 s).
- **Validacion prevista**: test portado de A3 (stress) adaptado a tokio con reloj pausado; A1/A2 se validan con el equivalente async (`call(|| async {..})` y `define_failure_fn`) como test portado de CircuitBreakerTest.java en su forma Rust; sin oraculo (la variante estress es no determinista).
- **Decisiones**: Q-ASK-3, Q-ASK-4, Q-ASK-9 (fachada Java)
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-012 - CircuitBreaker: defineFailureFn y exception-allowlist

- **Contrato observable**: [contractual por spec] defineFailureFn(Try[T]) decide si un resultado cuenta como fallo (por defecto: Failure no permitida). exception-allowlist (FQCN, tambien via causa de CompletionException) hace que esas excepciones no cuenten como fallo.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:319-356,747-758,804-855 ; actor/src/main/scala/org/apache/pekko/pattern/CircuitBreakersRegistry.scala:84 ; actor/src/main/resources/reference.conf:1488-1493 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:84-92,206-215,227-236,337-391,540-569,660-705,762-802
- **Condiciones**: allowlist vacia: isIgnoredException siempre false.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-ASK-011.1 ; AC-ASK-013
- **Equivalente Rust propuesto**: closure `is_failure: Fn(&Result<T,E>) -> bool` + `allowlist: HashSet<&str>` por tipo/nombre de error **Diferencias observables**: El FQCN de excepcion de Java no existe: la allowlist en Rust compara por nombre de tipo registrado (Q-ASK-4).
- **Aserciones**:
  - A1: HalfOpen: excepcion definida como exito cierra el breaker - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:205-215.
  - A2: HalfOpen: numero par definido como fallo reabre - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:227-236.
  - A3: Closed: numero par cuenta como fallo y el valor se devuelve igual (result == 2) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:337-346.
  - A4: Closed: excepcion definida como exito reinicia el conteo a 0 - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:369-391.
  - A5: Identificado: AllowException (allowlist) -> tras Future(throwAllowException) se dispara onCallSuccess (no abre) - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:773-778; con defineFailureFn anyExceptionIsFailure la misma excepcion SI abre - :793-800.
  - A6: CompletionException con causa en allowlist se trata como permitida - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:747-752; *no afirmada por spec*.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-4, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-013 - CircuitBreakersRegistry (breakers por id desde config)

- **Contrato observable**: [contractual por spec] CircuitBreaker(id)(system) obtiene o crea (computeIfAbsent) un breaker por id usando la seccion `pekko.circuit-breaker.<id>` con fallback a `default`; la telemetria se inicia por id.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/CircuitBreakersRegistry.scala:35-101 ; actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:63-70 ; actor/src/main/resources/reference.conf:1454-1495 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:95-106,762-802
- **Condiciones**: Config ausente de `pekko.circuit-breaker.default` -> ConfigException (no manejado).
- **Orden / concurrencia / ciclo de vida**: computeIfAbsent atomico por clave.
- **Dependencias**: AC-EXT-001 ; AC-CFG-001
- **Equivalente Rust propuesto**: `CircuitBreakerRegistry` como extension: `HashMap<String, Arc<CircuitBreaker>>` bajo Mutex **Diferencias observables**: `get(id)` es private[pekko]; la entrada publica es `CircuitBreaker.apply(id)`.
- **Aserciones**:
  - A1: CircuitBreaker("identified") usa max-failures=1, call-timeout=100 ms, reset-timeout=200 ms y exception-allowlist de la config del test - actor-tests/src/test/scala/org/apache/pekko/pattern/CircuitBreakerSpec.scala:95-106,762-802.
  - A2: Si `config.hasPath(id)` -> `config.getConfig(id).withFallback(default)`, si no default - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreakersRegistry.scala:72-75; *no afirmada por spec*.
  - A3: Dos llamadas con el mismo id devuelven la misma instancia - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/CircuitBreakersRegistry.scala:99-100; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell) leyendo isOpen tras fallos con config pasada.
- **Decisiones**: Q-ASK-3, Q-X-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-014 - CircuitBreakerTelemetry (SPI)

- **Contrato observable**: [contractual por spec] Si `pekko.circuit-breaker.telemetry.implementations` tiene una clase se instancia por reflexion (ctor (String breakerId, ExtendedActorSystem)); con varias se usa un Ensemble que reenvia a todas; vacio/ausente -> Noop. Se enlaza a los listeners del breaker.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/internal/CircuitBreakerTelemetry.scala:35-168 ; actor/src/main/scala/org/apache/pekko/pattern/CircuitBreaker.scala:737-745 ; tests: - (sin specs upstream)
- **Condiciones**: Fallo al instanciar -> excepcion (`.get`). `stopped()` esta definido (CircuitBreakerTelemetry.scala:84,137,166) pero ningun archivo de pattern/ lo invoca (grep): hallazgo, nadie lo llama en 1.7.1.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-ASK-011.4 ; AC-ASK-013 ; AC-EXT-001
- **Equivalente Rust propuesto**: trait `CircuitBreakerTelemetry` + registro de fabricas por nombre (Q-X-2) **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Ausente la clave -> CircuitBreakerNoopTelemetry; 0 -> Noop; 1 -> instancia; >1 -> Ensemble - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/internal/CircuitBreakerTelemetry.scala (CircuitBreakerTelemetryProvider.start); *no afirmada por spec*.
  - A2: Metodos: onOpen, onClose, onHalfOpen, onCallSuccess(elapsedNanos), onCallFailure(elapsedNanos), onCallTimeoutFailure(elapsedNanos), onCallBreakerOpenFailure, stopped - derivada del codigo (idem); *no afirmada por spec*.
  - A3: La clave de config no aparece en reference.conf (solo se consulta con hasPath) - actor/src/main/resources/reference.conf (grep sin resultados): *hallazgo*; ver Q-ASK-6.
- **Oraculo**: no aplica: no hay specs ni salida observable sin una implementacion de telemetria.
- **Decisiones**: Q-ASK-6, Q-X-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-015.1 - BackoffSupervisor.props / BackoffOpts: parametros, validaciones y mensajes (GetCurrentChild, Reset, GetRestartCount, CurrentChild, RestartCount)

- **Contrato observable**: [contractual por spec] `BackoffOpts.onStop(childProps, childName, minBackoff, maxBackoff, randomFactor)` y `BackoffOpts.onFailure(...)` (Scala `FiniteDuration` y variante Java `java.time.Duration`) devuelven opciones inmutables (`BackoffOnStopOptions` / `BackoffOnFailureOptions`; cada `with*` devuelve una copia). Opciones comunes: `withAutoReset(resetBackoff)`, `withManualReset`, `withSupervisorStrategy(OneForOneStrategy)`, `withMaxNrOfRetries(n)`, `withReplyWhileStopped(msg)`, `withHandlerWhileStopped(ref)`; solo `onStop`: `withDefaultStoppingStrategy`, `withFinalStopMessage(pred)`. `BackoffSupervisor.props(options)` valida los parametros y devuelve las `Props` del supervisor (`BackoffOnStopSupervisor` u `BackoffOnRestartSupervisor`). Protocolo publico: `GetCurrentChild` -> `CurrentChild(Option[ActorRef])`; `GetRestartCount` -> `RestartCount(Int)`; `Reset` solo tiene efecto con `ManualReset`. Los mensajes internos `StartChild` y `ResetRestartCount(n)` son `DeadLetterSuppression` (no generan dead-letter warning).
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/BackoffOptions.scala:27-259 (fabricas `BackoffOpts`) ; actor/src/main/scala/org/apache/pekko/pattern/BackoffOptions.scala:328-459 (opciones, `props`, `BackoffReset`/`HandlingWhileStopped`) ; actor/src/main/scala/org/apache/pekko/pattern/BackoffSupervisor.scala:29-98 (`props(options)`, mensajes publicos e internos) ; actor/src/main/scala/org/apache/pekko/pattern/HandleBackoff.scala:25-79 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:60-66 (fabricas de opciones del spec) ; actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:69-81,83-90,119-139,141-186
- **Precondiciones**: `minBackoff > 0`, `maxBackoff >= minBackoff`, `0.0 <= randomFactor <= 1.0`; con `AutoReset(resetBackoff)` (valor por defecto = `AutoReset(minBackoff)` cuando no se llama `withAutoReset`/`withManualReset`) se exige `minBackoff <= resetBackoff <= maxBackoff`. Se validan al llamar `props` (no al construir las opciones ni al llamar `with*`).
- **Comportamiento**: (1) `props` construye el supervisor con el reset efectivo (`reset.getOrElse(AutoReset(minBackoff))`), la `OneForOneStrategy` (por defecto `OneForOneStrategy()(defaultStrategy.decider)`, es decir maxNrOfRetries=-1 y ventana infinita), `handlingWhileStopped` (por defecto `ForwardDeathLetters`) y `finalStopMessage` (solo onStop). (2) `withSupervisorStrategy(s)` reemplaza la estrategia entera y por tanto el `maxNrOfRetries` previo (doc BackoffOptions.scala:285-289); `withMaxNrOfRetries(n)` = `supervisorStrategy.withMaxNrOfRetries(n)`; `withDefaultStoppingStrategy` crea `OneForOneStrategy(maxNrOfRetriesActual)(stoppingStrategy.decider)` (conserva maxNrOfRetries pero pierde ventana y `loggingEnabled`). (3) El hijo se crea en `preStart` con `context.actorOf(childProps, childName)` y se vigila. (4) `GetCurrentChild` responde `CurrentChild(child)` al sender (None mientras no hay hijo); `GetRestartCount` responde `RestartCount(restartCount)`. (5) `Reset` con `ManualReset` pone `restartCount = 0`; con `AutoReset` se trata como `unhandled(Reset)`. (6) Cualquier otro mensaje cuyo sender es el hijo actual se reenvia al padre del supervisor (con el supervisor como sender); el resto va a `handleMessageToChild` (ver .2/.3/.4).
- **Errores**: `IllegalArgumentException` desde `require`, cuyo mensaje lleva el prefijo de Scala `requirement failed: `: "minBackoff must be > 0", "maxBackoff must be >= minBackoff", "randomFactor must be between 0.0 and 1.0"; el `require` de `AutoReset` no tiene mensaje (queda "requirement failed"). Momento: al evaluar `BackoffSupervisor.props(options)` (sincrono, antes de crear el actor).
- **Orden / concurrencia**: Las opciones son valores inmutables sin estado compartido; el supervisor procesa los mensajes uno a uno en su mailbox. `restartCount` y `child` solo se tocan desde el actor.
- **Dependencias**: AC-ASK-015.2 ; AC-ASK-015.3 ; AC-ASK-015.4 ; AC-ASK-015.5 ; AC-ASK-015.6 ; AC-SCH-001 ; AC-SUP-001
- **Equivalente Rust propuesto**: builder consumidor `BackoffOpts::on_stop(..)` / `on_failure(..)` -> `BackoffOnStopOptions` / `BackoffOnFailureOptions` (tipos distintos, como en Pekko, para que `with_default_stopping_strategy` y `with_final_stop_message` solo existan en on_stop) con `props(self) -> Result<Props, BackoffConfigError>`; `enum BackoffCommand { GetCurrentChild, GetRestartCount, Reset }` y respuestas `CurrentChild(Option<ActorRef>)`, `RestartCount(u32)`. Viabilidad: alta (todo es datos + un actor). Paridad: se preservan los errores de validacion con el mismo texto (con prefijo `requirement failed: ` solo si Q-X-5 decide replicar el formato de `require`; el texto base es el contractual), el orden de evaluacion (en `props`, no en el builder) y la precedencia "last wins" de los `with*`. **Diferencias**: `Duration` negativa no existe (tipo sin signo) y `Duration::ZERO` cubre `minBackoff == 0`; `randomFactor` `f64` (NaN debe rechazarse: en Scala `0.0 <= NaN` es falso y tambien falla).
- **Aserciones**:
  - A1: Un supervisor `onStop` y otro `onFailure` creados con `props(options)` reenvian "hello" al hijo (llega al `testActor`) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:83-90 (con `Child` de :35-40 y fabricas de :60-66).
  - A2: `GetCurrentChild` devuelve `CurrentChild(Some(c1))`; tras `c1 ! PoisonPill` y Terminated aparece un hijo distinto (`GetCurrentChild` en `awaitAssert`) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:69-81.
  - A3: `GetRestartCount` responde `RestartCount(0)` al inicio y `RestartCount(1)` tras la primera detencion del hijo - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:119-139 (con `withDefaultStoppingStrategy` y `c1 ! "boom"`).
  - A4: Con `withManualReset` el hijo (`ManualChild`) envia `BackoffSupervisor.Reset` a su padre tras cada mensaje: tras el reinicio `RestartCount(1)`; despues de "hello" -> eco y `Reset` procesado, `RestartCount(0)`; (`Reset` enviado por el hijo se maneja antes que el reenvio al padre porque `case Reset` precede a `case msg if child.contains(sender())`) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:141-186 (hijo en :42-54).
  - A5: Los tres `require` de parametros y el `require` sin mensaje de `AutoReset` - *no afirmada por spec* (ningun test de BackoffSupervisorSpec ni de BackoffOnRestartSupervisorSpec los ejercita; grep de "minBackoff must"/"randomFactor must" en actor-tests sin resultados). Caracterizacion propuesta: `props` con minBackoff=0 -> Err("minBackoff must be > 0"); maxBackoff<minBackoff -> Err("maxBackoff must be >= minBackoff"); randomFactor=-0.1 y 1.1 -> Err("randomFactor must be between 0.0 and 1.0"); `withAutoReset(minBackoff/2)` y `withAutoReset(maxBackoff*2)` -> Err (violacion de rango); `withManualReset` no valida resetBackoff.
  - A6: `withSupervisorStrategy` descarta el maxNrOfRetries previo y `withDefaultStoppingStrategy` lo conserva; `withMaxNrOfRetries` tras `withSupervisorStrategy` lo reaplica - *no afirmada por spec* (derivada de BackoffOptions.scala:366-377). Caracterizacion propuesta: leer la estrategia efectiva del supervisor tras `with_max_nr_of_retries(3).with_supervisor_strategy(s)` -> max = el de `s`.
  - A7: `Reset` en AutoReset se trata como `unhandled`: no cambia `restartCount` y publica `UnhandledMessage` en el event stream - *no afirmada por spec* (derivada de HandleBackoff.scala:55-59). Caracterizacion propuesta: suscribir al event stream y comprobar `UnhandledMessage` con `Reset`.
  - A8: `StartChild` y `ResetRestartCount` internos no generan warning de dead letter (marcados `DeadLetterSuppression`) - *no afirmada por spec* (BackoffSupervisor.scala:307,313).
- **Validacion prevista**: test portado (A1-A4 de BackoffSupervisorSpec contra el actor Rust, con timeouts dilatados) + caracterizacion nueva para A5-A8 (marcada como tal, no como test original de Pekko) + diferencial con el oraculo (jshell) para los mensajes de `require` de `props` (determinista; fuente `source` por defecto de `tools/oracle/run.sh`).
- **Decisiones**: Q-ASK-7 (composicion de strategy; ver AC-ASK-015.6), Q-X-3 (mensajes dinamicos), Q-X-5 (fallos como Result vs excepcion; define si el prefijo `requirement failed: ` se replica)
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-015.2 - BackoffOpts.onStop: reinicio del hijo tras su detencion con backoff exponencial

- **Contrato observable**: [contractual por spec] El supervisor crea el hijo; cuando el hijo se detiene (Terminated) programa StartChild tras calculateDelay(restartCount, min, max, randomFactor) e incrementa restartCount; reenvia (forward) los mensajes al hijo. La estrategia efectiva compone el decider del usuario con el decider por defecto (ver AC-ASK-015.6): en onStop un `Restart` NO pasa por el backoff (reinicio inmediato normal); solo un hijo que se detiene (Stop del decider o parada propia, p. ej. `PoisonPill`) dispara el backoff.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnStopSupervisor.scala:40-119 ; actor/src/main/scala/org/apache/pekko/pattern/HandleBackoff.scala:25-79 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:92-139,292-339
- **Condiciones**: Si strategy no es OneForOneStrategy maxNrOfRetries = -1 (BOS:78-81). Cuando se excede: log.debug("Terminating on restart #{} which exceeds max allowed restarts ({})") y context.stop(self) (BOS:89-93).
- **Orden / concurrencia / ciclo de vida**: Terminated -> restartCount+1 -> scheduleOnce(StartChild) -> startChild solo si child.isEmpty.
- **Dependencias**: AC-ASK-015.1 ; AC-ASK-015.6 ; AC-ASK-009.2 ; AC-SUP-001
- **Equivalente Rust propuesto**: actor `BackoffOnStopSupervisor` con timer interno y `child: Option<ActorRef>` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Tras `c1 ! PoisonPill` y Terminated aparece otro hijo c2 != c1 (awaitAssert GetCurrentChild) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:69-81 (corregido: antes citaba :97-103 y :122-134, que son los tests de estrategia custom y de withDefaultStoppingStrategy, ver AC-ASK-015.6).
  - A2: withDefaultStoppingStrategy: tras `c1 ! "boom"` el hijo termina y se reinicia; RestartCount pasa 0 -> 1 - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:119-138.
  - A3: maxNrOfRetries=2: tras 2 reinicios y una tercera parada el supervisor termina (Terminated) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:292-339.
  - A4: RestartCount aumenta 1 por cada Terminated del hijo - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:318-332.
  - A5: Si finalStopMessageReceived el supervisor se detiene al terminar el hijo (sin reinicio) - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnStopSupervisor.scala:75-76; ver AC-ASK-015.5.
  - A6: Un `Terminated` de un actor que no es el hijo actual (p. ej. un tercero vigilado por el supervisor) no coincide con `Terminated(ref) if child.contains(ref)` y cae en `handleBackoff` -> `handleMessageToChild`: se REENVIA al hijo como un mensaje mas (o a dead letters/handler si no hay hijo) - *no afirmada por spec*; derivada de actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnStopSupervisor.scala:72-73,99 y HandleBackoff.scala:72-77. Caracterizacion propuesta: nuevo watch externo, parar el vigilado y comprobar que el hijo recibe `Terminated`.
  - A7: Delay del reinicio = `calculateDelay(restartCount, min, max, randomFactor)` con el `restartCount` previo al incremento (el primer reinicio espera ~minBackoff); `StartChild` solo arranca si `child.isEmpty` - derivada de BackoffOnStopSupervisor.scala:82-87 y HandleBackoff.scala:41-43; la progresion 100 ms x2 no esta afirmada por BackoffSupervisorSpec (si por BackoffOnRestartSupervisorSpec:102-133 para onFailure, ver .3 A2); *no afirmada por spec* para onStop. Caracterizacion propuesta: `Child` con minBackoff=200 ms, randomFactor=0: tres paradas seguidas -> reinicios tras ~200, 400, 800 ms.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-7, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-015.3 - BackoffOpts.onFailure: reinicio del hijo tras fallo con backoff; traduccion de Restart a Stop+StartChild

- **Contrato observable**: [contractual por spec] El supervisor traduce cualquier directiva Restart del decider en Stop del hijo, espera su Terminated y reinicia tras el backoff; maxNrOfRetries/withinTimeRange de la OneForOneStrategy se respetan (reset del contador por ventana); si el hijo termina por si solo el supervisor termina.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnRestartSupervisor.scala:40-124 ; actor/src/main/scala/org/apache/pekko/pattern/HandleBackoff.scala:25-79 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:93-99,101-132,134-142,144-149,163-202,204-219,221-253,255-289 ; actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:341-392
- **Condiciones**: Excedido: log.debug igual que onStop y `become(receive); stop(self)` (BORS:77-86).
- **Orden / concurrencia / ciclo de vida**: waitChildTerminatedBeforeBackoff ignora StartChild hasta el Terminated del hijo (BORS:94-102).
- **Dependencias**: AC-ASK-015.1 ; AC-ASK-015.6 ; AC-SUP-001
- **Equivalente Rust propuesto**: actor `BackoffOnFailureSupervisor` con supervisor_strategy propia **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: El hijo terminando por si mismo termina al supervisor - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:93-99.
  - A2: Backoff exponencial: ~200 ms, 400, 800, 1600 entre arranques (STARTED) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:101-132.
  - A3: Excepciones que la estrategia manda Stop detienen al supervisor - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:134-142.
  - A4: Mensajes del hijo se reenvian al padre del supervisor - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:144-149.
  - A5: Acepta comandos (GetCurrentChild/GetRestartCount) mientras el hijo se esta deteniendo (CurrentChild sigue siendo el hijo hasta Terminated) - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:163-202.
  - A6: Respeta maxNrOfRetries y withinTimeRange; reinicia fuera de la ventana - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:204-289.
  - A7: maxNrOfRetries=2 con onFailure: tras el tercer fallo el supervisor termina - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:341-392.
  - A8: Con onFailure cualquier `Terminated(c)` no esperado (el hijo termina por si mismo, p. ej. `context.stop(self)` en "DIE") detiene al supervisor con debug "Terminating, because child [c] terminated itself"; esto es exactamente A1 (BackoffOnRestartSupervisorSpec:94-100) y ademas incluye cualquier otro actor vigilado - derivada de BackoffOnRestartSupervisor.scala:106-110; *no afirmada por spec* para actores distintos del hijo.
  - A9: En el modo `waitChildTerminatedBeforeBackoff` los `StartChild` se ignoran y los demas mensajes siguen por `handleBackoff` (GetCurrentChild devuelve el hijo viejo hasta su Terminated; A5) - BackoffOnRestartSupervisor.scala:95-104; ya afirmado por BackoffOnRestartSupervisorSpec:164-203 en lo observable. Detalle derivado: la ventana `withinTimeRange` finita programa `ResetRestartCount(nextRestartCount)` solo cuando `restartCount == 0` (BackoffOnRestartSupervisor.scala:69-75), por lo que reinicios posteriores dentro de la ventana no reprograman el reset - *no afirmada por spec* en esa formulacion exacta (A6 afirma el efecto total).
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-7, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-015.4 - BackoffSupervisor: manejo de mensajes mientras no hay hijo (replyWhileStopped, handlerWhileStopped, deadLetters) y reset automatico/manual

- **Contrato observable**: [contractual por spec] Sin hijo: por defecto reenvia a deadLetters; withReplyWhileStopped(x) responde x al sender; withHandlerWhileStopped(ref) reenvia a ref. El contador de reinicios se resetea automaticamente (AutoReset: si tras resetBackoff no hubo mas reinicios) o con el mensaje Reset (ManualReset).
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/HandleBackoff.scala:45-78 ; actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnStopSupervisor.scala:101-118 ; actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnRestartSupervisor.scala:111-124 ; actor/src/main/scala/org/apache/pekko/pattern/BackoffOptions.scala:361-378,452-453 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:141-186,188-270
- **Condiciones**: Mensajes que vienen del hijo (sender == hijo) se reenvian al padre del supervisor (HB:72-74).
- **Orden / concurrencia / ciclo de vida**: ResetRestartCount programado con el scheduler del sistema.
- **Dependencias**: AC-ASK-015.2 ; AC-ASK-015.3
- **Equivalente Rust propuesto**: enum `WhileStopped { DeadLetters, ReplyWith(Msg), ForwardTo(ActorRef) }`; `enum ResetPolicy { Auto(Duration), Manual }` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: ManualReset: tras reiniciar RestartCount == 1; enviar `hello` y recibir eco; sin Reset sigue 1 y tras `Reset` vuelve a 0 - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:141-186.
  - A2: replyWhileStopped: mensaje "boom" con hijo detenido -> el sender recibe "child was stopped" - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:188-212.
  - A3: handlerWhileStopped(handler): "still there?" -> "not here!" del handler - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:214-244.
  - A4: Sin replyWhileStopped: el mensaje va a deadLetters (warning ".*boom.*" 1 vez) y el sender no recibe nada - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:246-270.
  - A5: AutoReset: ResetRestartCount(n) solo resetea si n == restartCount y > 0, programado resetBackoff tras StartChild - derivada del codigo actor/src/main/scala/org/apache/pekko/pattern/HandleBackoff.scala:46-64; *no afirmada por spec* (el spec no usa AutoReset explicito).
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-7
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-015.5 - BackoffOpts.onStop: finalStopMessage

- **Contrato observable**: [contractual por spec] Con withFinalStopMessage(pred): el mensaje que cumple pred se reenvia al hijo y el supervisor se detiene cuando el hijo termina (sin reinicio); si no hay hijo y el mensaje cumple pred, el supervisor se detiene de inmediato. Otros mensajes no detienen el supervisor.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnStopSupervisor.scala:72-77,101-118 ; actor/src/main/scala/org/apache/pekko/pattern/BackoffOptions.scala:343-346,378 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:394-431
- **Condiciones**: finalStopMessage solo existe en onStop (no en onFailure).
- **Orden / concurrencia / ciclo de vida**: finalStopMessageReceived se evalua tras el forward (BOS:104-107).
- **Dependencias**: AC-ASK-015.2
- **Equivalente Rust propuesto**: campo `final_stop_message: Option<Box<dyn Fn(&Msg)->bool>>` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Con finalStopMessage(_ == "stop"): el supervisor reenvia "stop" al hijo (eco) y al morir el hijo (PoisonPill) el supervisor termina - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:394-408.
  - A2: Sin recibir el final stop message el supervisor no termina aunque muera el hijo; "ping" va a deadLetters (warning) y recien al enviar "stop" el supervisor termina - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:410-430.
- **Oraculo**: oraculo: jshell con pekko-actor 1.7.1 permite comparar mensajes de excepcion y resultados deterministas; los tiempos solo con tolerancia.
- **Decisiones**: Q-ASK-7
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-015.6 - BackoffSupervisor: composicion de la estrategia de supervision del hijo (decider del usuario + decider por defecto, Escalate residual)

- **Contrato observable**: [contractual por spec] La estrategia efectiva con la que el supervisor de backoff supervisa a su hijo se obtiene componiendo el decider del usuario (`withSupervisorStrategy`, o `stoppingStrategy` con `withDefaultStoppingStrategy`, o el por defecto) con el decider por defecto de `Actor` (`defaultDecider`): para una excepcion `ex` primero se calcula la directiva por defecto (`defaultDecider` o `Escalate` si no esta definido) y luego el decider del usuario con ese valor como fallback. `maxNrOfRetries`, `withinTimeRange` y `loggingEnabled` se toman de la `OneForOneStrategy` del usuario. En `onStop` una estrategia que no es `OneForOneStrategy` se usa tal cual (el tipo de `withSupervisorStrategy` lo impide desde la API publica; solo alcanzable por la ruta deprecada `propsWithSupervisorStrategy`); en `onFailure` la estrategia es siempre `OneForOneStrategy`.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnStopSupervisor.scala:57-70 ; actor/src/main/scala/org/apache/pekko/pattern/internal/BackoffOnRestartSupervisor.scala:56-93 ; actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala:218-243 (defaultDecider, defaultStrategy, stoppingStrategy) ; actor/src/main/scala/org/apache/pekko/pattern/BackoffOptions.scala:285-290,366-377,420-425 ; tests: actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:92-117,119-139 ; actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:134-142
- **Precondiciones**: `AC-SUP-001` (modelo de directivas Resume/Restart/Stop/Escalate y `OneForOneStrategy` con ventana) disponible.
- **Comportamiento**: `defaultDecider`: `ActorInitializationException`, `ActorKilledException`, `DeathPactException` -> Stop; cualquier otra `Exception` -> Restart; un `Throwable` que no es `Exception` -> indefinido (-> Escalate por el `applyOrElse`). `stoppingStrategy.decider`: toda `Exception` -> Stop. El resultado por directiva: **onStop** — Stop: el hijo se detiene, llega `Terminated` y se aplica el backoff (ver .2); Restart: reinicio normal e inmediato por el supervisor (NO hay backoff: el doc de `propsWithSupervisorStrategy`, BackoffSupervisor.scala:158-161, lo dice expresamente); Resume y Escalate: normales. **onFailure** — toda directiva Restart (venga del usuario o del decider por defecto) se traduce a Stop del hijo mas backoff (ver .3); las demas directivas (Stop, Resume, Escalate) se devuelven sin cambios (Stop del hijo termina el supervisor: .3 A3).
- **Errores**: ninguno propio; una excepcion no definida por ningun decider escala al padre del supervisor.
- **Orden / concurrencia**: El decider se evalua en el hilo del supervisor padre del supervisor de backoff (el que supervisa al `BackoffSupervisor`) al procesar el fallo del hijo; en `onFailure` la directiva tiene efectos laterales (cambia `become`, programa `ResetRestartCount`), por tanto el decider compuesto NO es una funcion pura.
- **Dependencias**: AC-SUP-001 ; AC-ASK-015.1 ; AC-ASK-015.2 ; AC-ASK-015.3
- **Equivalente Rust propuesto**: estrategia del hijo como `fn decide(&Failure) -> Directive` compuesto en el constructor del supervisor (`user_decider.or_else(default_decider).unwrap_or(Escalate)`); `OneForOneStrategy { max_nr_of_retries: i32, within: Option<Duration>, logging: bool }`. Viabilidad: depende de que el modelo de supervision de rakka (AC-SUP-001) exponga una directiva por fallo del hijo; sin `Escalate`/`Stop`/`Restart` por hijo no es portable. Paridad: se preserva el orden de composicion (usuario antes que defecto), la traduccion Restart->Stop+backoff en onFailure y el reinicio inmediato en onStop. **Diferencias**: en Rust los fallos son panics o `Result::Err` del actor (Q-X-5): `Throwable` vs `Exception` no existe; el equivalente de "no `Exception`" debe decidirse (p. ej. panics sin captura -> Escalate).
- **Aserciones**:
  - A1: `onStop` + `withSupervisorStrategy(OneForOne{ TestException => Stop })`: `c1 ! "boom"` termina `c1` y aparece otro hijo distinto - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:92-113.
  - A2: `onFailure` + `withSupervisorStrategy(OneForOne{ TestException => Restart })`: `c1 ! "boom"` termina `c1` (Restart traducido a Stop) y aparece otro hijo distinto tras el backoff - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:92-117 (segunda llamada, linea :115).
  - A3: `onStop` + `withDefaultStoppingStrategy`: `c1 ! "boom"` detiene al hijo, `RestartCount` pasa de 0 a 1 y aparece un hijo nuevo - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffSupervisorSpec.scala:119-139.
  - A4: `onFailure` con strategy que devuelve `Stop` para `StoppingException` y el resto por el decider por defecto (Restart): "THROW_STOPPING_EXCEPTION" detiene el supervisor - actor-tests/src/test/scala/org/apache/pekko/pattern/BackoffOnRestartSupervisorSpec.scala:134-142 (estrategia en :74-76).
  - A5: Un `Throwable` no definido por ninguno de los dos deciders escala al padre; `ActorInitializationException`/`ActorKilledException`/`DeathPactException` -> Stop aun con decider de usuario que no los cubre - *no afirmada por spec*; derivada del codigo BackoffOnStopSupervisor.scala:61-67 + FaultHandling.scala:218-223. Caracterizacion propuesta: hijo que lanza `ActorInitializationException` con `withSupervisorStrategy` parcial -> Terminated -> backoff (onStop) / supervisor termina (onFailure).
  - A6: En `onStop`, un `Restart` del decider reinicia al hijo de inmediato sin incrementar `restartCount` - *no afirmada por spec* (el doc del scaladoc lo afirma, BackoffSupervisor.scala:158-161). Caracterizacion propuesta: estrategia `Restart` en onStop, `c1 ! "boom"` -> mismo `ActorRef` (`CurrentChild` igual) y `RestartCount(0)`.
- **Validacion prevista**: test portado (A1-A4, dependen de AC-SUP-001) + caracterizacion nueva (A5-A6, marcada como tal) + diferencial con oraculo para A5/A6 (determinista: refs y conteos, sin timing).
- **Decisiones**: Q-ASK-7 (composicion del decider y traduccion de Restart a Stop; el comportamiento observable se conserva si AC-SUP-001 ofrece la directiva por hijo), Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-016 - Backoff (API vieja) / BackoffOptions deprecada

- **Contrato observable**: [contractual] API publica deprecada (`@deprecated since Akka 2.5.22`, `Backoff.scala:28-29`) que sigue formando parte de los jar de Pekko 1.7.1: (a) `Backoff.onFailure/onStop(childProps, childName, minBackoff, maxBackoff, randomFactor[, maxNrOfRetries])` (variantes `FiniteDuration` y `java.time.Duration`; las que no llevan `maxNrOfRetries` estan ademas deprecadas desde Akka 2.5.17 y equivalen a -1) -> `BackoffOptions` con `withAutoReset`, `withManualReset`, `withSupervisorStrategy`, `withDefaultStoppingStrategy`, `withMaxNrOfRetries`, `withReplyWhileStopped`, `withFinalStopMessage`; (b) `BackoffSupervisor.props(options: BackoffOptions)` = `options.props`; (c) las sobrecargas deprecadas `BackoffSupervisor.props(childProps, childName, min, max, randomFactor[, maxNrOfRetries])` y `BackoffSupervisor.propsWithSupervisorStrategy(...)` (todas crean un `BackoffOnStopSupervisor`, con `AutoReset(minBackoff)` y `ForwardDeathLetters`); (d) el constructor publico `final class BackoffSupervisor` (deprecado) que extiende `BackoffOnStopSupervisor` con tres constructores auxiliares por compatibilidad binaria. Todo delega en el mismo motor que `BackoffOpts` (AC-ASK-015.*): no hay semantica propia salvo las diferencias listadas abajo.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/Backoff.scala:26-33 (1.7.1) (deprecacion), :82-261,318-519 (fabricas `onFailure`/`onStop`: solo reenvian a `BackoffOptionsImpl` y a `.withMaxNrOfRetries`) ; actor/src/main/scala/org/apache/pekko/pattern/Backoff.scala:520-643 (1.7.1) (`BackoffOptions`, `BackoffOptionsImpl`, `props`, `BackoffType`) ; actor/src/main/scala/org/apache/pekko/pattern/BackoffSupervisor.scala:23 (1.7.1) (props/propsWithSupervisorStrategy deprecados, retirados en 2.0.0) ; actor/src/main/scala/org/apache/pekko/pattern/BackoffSupervisor.scala:98-99 (1.7.1) (clase `BackoffSupervisor` y constructores, retirados en 2.0.0) ; tests: no existe ningun test de actor-tests/ que use `Backoff.on*`, `BackoffOptions` ni `BackoffSupervisor.props(childProps,...)` (comprobado con grep sobre `actor-tests/`, `actor-typed*/`, `persistence*/`, `docs/src/test/`: el unico uso de `BackoffSupervisor.props(` en tests es con `BackoffOpts`, p. ej. BackoffSupervisorSpec.scala:65-66, docs/src/test/scala/docs/pattern/BackoffSupervisorDocSpec.scala:30-130)
- **Precondiciones**: las mismas validaciones que `BackoffOpts.props` (ver AC-ASK-015.1), evaluadas en `BackoffOptionsImpl.props` (Backoff.scala:601-609) y en `propsWithSupervisorStrategy` (BackoffSupervisor.scala:183-185).
- **Comportamiento**: `Backoff.onFailure` crea `BackoffOptionsImpl(RestartImpliesFailure, ..)` -> `BackoffOnRestartSupervisor`; `Backoff.onStop` crea `StopImpliesFailure` -> `BackoffOnStopSupervisor`. Diferencias respecto de `BackoffOpts` (todas derivadas del codigo): (1) un unico tipo `BackoffOptions` para ambos modos, por lo que `withFinalStopMessage` esta disponible tambien en `onFailure` pero se IGNORA en `RestartImpliesFailure` (Backoff.scala:613-624 no pasa `finalStopMessage` al `BackoffOnRestartSupervisor`); (2) no existe `withHandlerWhileStopped`; (3) `replyWhileStopped: Option[Any]` se mapea a `ReplyWith(msg)` o `ForwardDeathLetters`; (4) `BackoffSupervisor.props(childProps, ..., maxNrOfRetries)` aplica `maxNrOfRetries` solo si `SupervisorStrategy.defaultStrategy` es `OneForOneStrategy` (siempre lo es) y `propsWithSupervisorStrategy` pasa la estrategia tal cual (cualquier `SupervisorStrategy`, no solo `OneForOneStrategy`); (5) el 4o constructor de la clase `BackoffSupervisor` usa `AutoReset(minBackoff)` y `None` en replyWhileStopped/finalStopMessage.
- **Errores**: `IllegalArgumentException` con prefijo `requirement failed: ` y los mismos textos de AC-ASK-015.1 (Backoff.scala:602-609; BackoffSupervisor.scala:183-185). Un `maxBackoff < minBackoff` etc. falla al evaluar `props`, no al construir las opciones.
- **Orden / concurrencia**: identico a AC-ASK-015.2/.3.
- **Dependencias**: AC-ASK-015.1 ; AC-ASK-015.2 ; AC-ASK-015.3 ; AC-ASK-015.6
- **Equivalente Rust propuesto**: ninguno propio si Q-ASK-8 se acepta (se propone no portar: el unico contenido no cubierto por `BackoffOpts` es (1)/(2)/(4)/(5), todos artefactos de compatibilidad binaria). Si el Owner exige portarla: `BackoffOptions` como alias de un builder que construye `BackoffOnStopOptions`/`BackoffOnFailureOptions` segun un `BackoffType` y descarta `final_stop_message` en modo failure. Viabilidad: trivial. Paridad: solo cambia la superficie, no el comportamiento del supervisor.
- **Aserciones**: *no afirmada por spec* para todas (no hay tests de la API deprecada en Pekko 1.7.1). Caracterizaciones propuestas (nuevas, no tests originales): A1: `Backoff.onStop(.., maxNrOfRetries = 2)` se comporta como `BackoffOpts.onStop(..).withMaxNrOfRetries(2)` (equivalencia con BackoffSupervisorSpec.scala:292-339); A2: `Backoff.onFailure(..).withFinalStopMessage(_ == "stop")` no detiene el supervisor al recibir "stop" (finalStopMessage ignorado, Backoff.scala:613-624); A3: `BackoffSupervisor.props(child, "c", min, max, rf)` equivale a `BackoffOpts.onStop(..)` con `withSupervisorStrategy(defaultStrategy)`; A4: las validaciones de `props` coinciden con AC-ASK-015.1 A5.
- **Validacion prevista**: si el Owner decide NO portar (Q-ASK-8): ninguna (la fila queda excluida con decision registrada); si decide portar: caracterizaciones A1-A4 contra el oraculo (jshell: `Backoff.onStop(..).props` compara `GetRestartCount` y finalStopMessage).
- **Decisiones**: Q-ASK-8 (portar vs excluir; la fila sigue en alcance con impl=pending hasta decision del Owner)
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-ASK-017 - Patterns / PatternsCS (fachadas Java)

- **Contrato observable**: [contractual] `object Patterns` (Java API, no deprecada) y `object PatternsCS` (deprecada desde Akka 2.5.19, `Patterns.scala:895`) exponen con tipos Java (`java.time.Duration`, `CompletionStage`, `Callable`, `japi.Function`, `BiPredicate`, `Optional`) las mismas operaciones que el paquete `pattern`: `ask` (ActorRef y ActorSelection; `Timeout`, `java.time.Duration` o `timeoutMillis: Long`), `askWithStatus` (solo `Patterns`, solo `ActorRef`, solo `java.time.Duration`), `askWithReplyTo` (mensaje con `replyTo` via `extended.ask`), `pipe` (Future y CompletionStage), `gracefulStop` (con y sin mensaje de parada), `after`/`timeout` (Callable y variantes deprecadas con valor ya creado) y `retry` (12 sobrecargas: sin demora, delay fijo, delayFunction `IntFunction[Optional[Duration]]`, backoff min/max/randomFactor, cada una con y sin `shouldRetry: BiPredicate[T, Throwable]`, con `ClassicActorSystemProvider` o con `Scheduler`+`ExecutionContext`). No tienen semantica propia salvo las diferencias que siguen.
- **Fuente**: actor/src/main/scala/org/apache/pekko/pattern/Patterns.scala:31-870 (`Patterns`) ; actor/src/main/scala/org/apache/pekko/pattern/Patterns.scala:870 (`PatternsCS`) ; actor/src/main/scala/org/apache/pekko/pattern/FutureTimeoutSupport.scala:25-149 (variantes CompletionStage) ; tests: actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:81-112,114-126,128-202,204-217,219-251,253-284,286-310,312-339,341-476,478-567,569-615,617-634
- **Precondiciones**: los argumentos `Callable` de `retry` no pueden ser `null`; `minBackoff`/`maxBackoff` de las sobrecargas con backoff no pueden ser `null`.
- **Comportamiento**: cada metodo delega 1:1 en `ask`, `askWithStatus`, `pipe`, `gracefulStop`, `after`/`afterCompletionStage`/`timeoutCompletionStage` o `retry` del paquete (ver AC-ASK-001.*, 003, 004, 005, 006, 007, 008, 009.*). Diferencias derivadas del codigo: (1) los resultados se devuelven como `Future[AnyRef]`/`CompletionStage[AnyRef]`/`java.lang.Boolean` (borrado de tipos, el llamador hace el cast); (2) `retry` Java envuelve `attempt.call().asScala` en el `() => ...` que recibe `retry` de Scala, de modo que una excepcion lanzada por `call()` cuenta como intento fallido (AC-ASK-009.1) y la validacion de `null` es previa y sincrona; (3) `timeout` y `after` para `CompletionStage` usan `java.time.Duration`, por lo que el mensaje del `TimeoutException` es "Timeout of PT0.2S expired" (formato ISO-8601 de `Duration.toString`) y no "Timeout of 200 milliseconds expired" (Scala) (FutureTimeoutSupport.scala:117-153 y PatternsTest.java:552-562); (4) `after(Duration, ClassicActorSystemProvider, Callable)` toma scheduler y dispatcher del `classicSystem`.
- **Errores**: `IllegalArgumentException` con prefijo `requirement failed: ` en `retry` Java: "Parameter attempt should not be null." (Patterns.scala:515,544,648,692,718,782,815,840,881), "Parameter minBackoff should not be null." y, por un defecto de copia (mismo texto para ambos), "Parameter minBackoff should not be null." tambien cuando `maxBackoff == null` (Patterns.scala:649-650, 693-694) - caracteristica a decidir (replicar el texto erroneo o corregirlo; el Owner solo si se porta la fachada).
- **Orden / concurrencia**: las de AC-ASK-001..009.
- **Dependencias**: AC-ASK-001.1 ; AC-ASK-003 ; AC-ASK-004 ; AC-ASK-005 ; AC-ASK-006 ; AC-ASK-007 ; AC-ASK-008 ; AC-ASK-009.1 ; AC-ASK-009.2 ; AC-ASK-009.3
- **Cláusula retirada en 2.0.0 (W-01, Q-X-29)**: PatternsCS; evidencia actor/src/main/mima-filters/2.0.x.backwards.excludes/remove-deprecated-methods.excludes:76. No es una obligación de esta fila. La garantía la conserva: Patterns.
- **Equivalente Rust propuesto**: ninguno propio (Q-ASK-9 propone no portar: la API Rust es unica y asincrona; `CompletionStage`, `Callable`, `Optional`, `BiPredicate`, `Timeout` Java y `timeoutMillis` no tienen representacion distinta). Los comportamientos observables que SI importan quedan cubiertos por las filas delegadas: tipo de excepcion y texto de `AskTimeoutException`, "Timeout of <d> expired" y numero de intentos de `retry` (4 llamadas con attempts=3, PatternsTest.java:266-288). Unica diferencia no cubierta por otra fila: el formato ISO-8601 de la duracion en el mensaje de `timeout` de la API CompletionStage (ver abajo); en Rust un unico formato de `Display` para `Duration` (el de AC-ASK-008) basta. Si el Owner exige portar: modulo `patterns_compat` con funciones finas sobre la API principal. Viabilidad: trivial.
- **Aserciones**:
  - A1: `ask(actor, "hey!", 3000)` completa con `JavaAPITestActor.ANSWER` - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:81-90 ; `ask(selection, new Identify("yo!"), 3000)` devuelve el `ActorIdentity` del actor - :94-104 ; version CompletionStage con `Duration.ofSeconds(3)` - :106-128.
  - A2: `askWithReplyTo` con fabrica `replyTo -> Message(text, replyTo)` responde el texto, para ActorRef y ActorSelection, con `Timeout`, `Duration` y millis - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:128-217.
  - A3: `pipe(Futures.successful("ho!"), dispatcher).to(probe.ref())` y `.to(selection)` entregan el valor; igual con `CompletableFuture` - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:219-251.
  - A4: `retry(() -> completedFuture, 3, ec)` devuelve el valor; con un `Callable` que siempre falla y `attempts = 3`, el fallo final es el del 4o intento (mensaje "4") y el contador vale 4 (1 + 3 reintentos) - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:253-284.
  - A5: `retry` con backoff (100 ms, 200 ms, 0.2), fallando 3 veces y teniendo exito al 4o, devuelve el valor; `retry` con delay fijo de 200 ms y con `Callable<CompletionStage>` devuelven el valor - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:286-339.
  - A6: `after(200 ms, scheduler, ec, () -> failed(IllegalStateException))` completa fallando con `IllegalStateException` (Future) o `ExecutionException` (CompletionStage); con exito devuelve el valor; `after` no bloquea frente a un `Future` inmediato (gana el inmediato) - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:341-567.
  - A7: `timeout(200 ms, scheduler, ec, () -> completed(expected))` devuelve el valor - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:569-581. Los dos tests siguientes (`testFailedCompletedStageWithTimeout` :532-550 y `testCompletedWithTimeout` :552-562) solo afirman dentro de un `catch (ExecutionException)`: si la excepcion no se produce el test pasa sin aserciones; lo que afirman SI se produce es causa `IllegalStateException("Illegal!")` y causa `TimeoutException` con mensaje exacto "Timeout of PT0.2S expired".
  - A8: `gracefulStop(target, 200 ms)` (Future y CompletionStage) devuelve `true` para un actor que responde a todo y se detiene con el `PoisonPill` por defecto - actor-tests/src/test/java/org/apache/pekko/pattern/PatternsTest.java:617-634.
  - A9: `PatternsCS` (deprecada) y las sobrecargas de `Patterns` con `Timeout`/millis/valor ya creado, `askWithStatus` Java y los `require` de nulos - *no afirmada por spec* (el test de `Patterns` no cubre `PatternsCS` ni los mensajes de `require`; `askWithStatus` Java esta afirmado por StatusReplyTest.java:80-116, ver AC-ASK-005).
- **Validacion prevista**: si no se porta (Q-ASK-9): ninguna validacion propia; las filas delegadas se validan con sus specs (PatternSpec, RetrySpec, AskSpec, ...) y, para la diferencia de formato del mensaje de `timeout`, un test diferencial con el oraculo (jshell, determinista). Si se porta: test portado de PatternsTest.java (A1-A8) contra la fachada.
- **Decisiones**: Q-ASK-9 (portar vs excluir; la fila sigue en alcance con impl=pending hasta decision del Owner), Q-ASK-1 (modelo de Future), Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-001.1 - DSL de estado: State (goto/stay/stop/using/replying/forMax), Event(event, stateData), StopEvent, Reason, NullFunction

- **Contrato observable**: [contractual por spec] State es inmutable: goto(s) conserva el stateData actual; stay() = goto(estado actual) en modo silencioso (no dispara onTransition); using(d) cambia los datos; replying(x) acumula respuestas (orden de llamada); forMax(d) fija el timeout del estado (Duration.Inf deshabilita, no finito/otro = usa el del estado); stop(reason, data) = stay().using(data) con razon. FSM.NullFunction no esta definida en ningun valor.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:29-101,174-351,432-535 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:209-222,354-386 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:198-290
- **Condiciones**: Reason = Normal | Shutdown | Failure(cause: Any). SilentState sobrescribe copy para conservar el modo silencioso.
- **Orden / concurrencia / ciclo de vida**: n/a: valores inmutables; el efecto ocurre al devolverse el State al motor (ver .2).
- **Dependencias**: AC-CELL-001 ; AC-FSM-002
- **Equivalente Rust propuesto**: trait `Fsm<S, D>`; `struct FsmState<S, D> { name, data, timeout: Option<Duration>, stop_reason: Option<StopReason>, replies: Vec<Msg>, notifies: bool }` con builder (`goto`, `stay`, `using`, `replying`, `for_max`) **Diferencias observables**: En Rust el stateData generico D y el estado S requieren `Eq + Hash`; los mensajes de respuesta son `Box<dyn Any + Send>` (Q-X-3).
- **Aserciones**:
  - A1: stop(FSM.Normal, "pigdog") entrega a onTermination StopEvent(Normal, 1, "pigdog") (datos actualizados) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:209-222.
  - A2: forMax(Duration.Inf) cancela el state timeout: tras StateTimeout inicial a los 300 ms y un OverrideTimeoutToInf no hay mas StateTimeout durante 1 s - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:354-386.
  - A3: goto(x) sin using conserva stateData (`FSM.State(nextStateName, currentState.stateData)`) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:500; *no afirmada por spec*.
  - A4: stay() es goto(estadoActual).withNotification(false) (SilentState) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:511-513; *no afirmada por spec* (si por FSMTransitionSpec:80-87).
  - A5: forMax: FiniteDuration -> Some(d); Duration.Inf -> marcador Long.MaxValue ns (deshabilita); cualquier otro (p. ej. Undefined/MinusInf) -> None - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:284-288; *no afirmada por spec*.
  - A6: replying(x) antepone a la lista; al aplicar se envian en orden de llamada (reverse) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:308-310,878-880,890-892; *no afirmada por spec*.
  - A7: Estados `State` son iguales por los 5 campos (stateName, stateData, timeout, stopReason, replies) y la igualdad NO incluye `notifies` (un `stay()` silencioso es igual a `goto(mismo estado)` con los mismos campos) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:239-248,265; *no afirmada por spec*.
  - A8: Un valor de `forMax` finito y negativo se guarda (`Some(neg)`) pero al aplicar la transicion el guard `d.length >= 0` lo descarta y se usa el timeout del estado; `forMax(Duration.Zero)` programa un `TimeoutMarker` inmediato - derivada de FSM.scala:282-286,901-907; *no afirmada por spec*. Extras de la API: extractor `->` (FSM.scala:161-165), `total2pf` para `onTransition((a,b) => ..)` (:688-692), `Reason` sellado {Normal, Shutdown, Failure(cause: Any)}, `LogEntry`.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-001.2 - Registro de when(estado, stateTimeout), initialize/startWith, despacho de eventos y composicion de funciones de estado

- **Contrato observable**: [contractual por spec] when(estado)(fn) registra una funcion parcial; registrar el mismo estado otra vez compone con orElse (la primera tiene prioridad) y conserva el stateTimeout previo si el nuevo es nulo. Un Event se despacha a la funcion del estado actual; si no esta definida se usa whenUnhandled (por defecto warning + stay). initialize() ejecuta makeTransition(estadoInicial) (dispara onTransition).
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:475-488,755-773,817-871,700-702 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:29-108,120-169 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:198-290 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:29-38
- **Condiciones**: Estado sin funcion registrada como destino de goto -> Failure("Next state <s> does not exist"), ver AC-FSM-006.1.
- **Orden / concurrencia / ciclo de vida**: Un solo hilo por mensaje (actor): una transicion = (1) enviar replies, (2) onTransition handlers en orden de registro, (3) gossip(Transition) a listeners, (4) currentState = nextState, (5) reprogramar state timeout (F:881-907).
- **Dependencias**: AC-FSM-001.1 ; AC-FSM-005
- **Equivalente Rust propuesto**: registro `HashMap<S, Vec<StateFn>>` y `fn process_event(&mut self, ev: Event<D>) -> FsmState<S,D>`; las "funciones parciales" son closures que devuelven `Option<FsmState>` **Diferencias observables**: Las funciones parciales de Scala (isDefinedAt) se modelan con Option: el orElse es el orden de registro.
- **Aserciones**:
  - A1: Lock FSM: secuencia de teclas correcta transita Locked -> Open y dispara onTransition, listeners y latch de bloqueo tras 1 s - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:120-169 (definicion :28-107).
  - A2: FSM.initialize() dispara el onTransition inicial 0 -> 0 ("caused by initialize(), OK") - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:29-38,83-85.
  - A3: Registrar el mismo estado dos veces: stateFunctions(name) = old.orElse(new), stateTimeouts(name) = new.orElse(old) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:755-763; *no afirmada por spec*.
  - A4: processEvent: `stateFunc.isDefinedAt(event)` ? apply : handleEvent(event) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:863-871; *no afirmada por spec*.
  - A5: receive procesa antes que el usuario: TimeoutMarker, Timer, SubscribeTransitionCallBack, Listen, UnsubscribeTransitionCallBack, Deafen; cualquier otro valor es un Event del usuario - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:817-856; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-002 - Transiciones: onTransition (goto incluido al mismo estado, no en stay), nextStateData, SubscribeTransitionCallBack/Listen/Deafen

- **Contrato observable**: [contractual por spec] onTransition handlers (PartialFunction[(S,S), Unit], TODOS los registrados se invocan por orden de registro cuando estan definidos para el par, no solo el primero: FSM.scala:679-682,803-806) corren antes del cambio de estado, con stateData = datos previos y nextStateData = datos nuevos; se disparan en goto (incluso al mismo estado) y no en stay(). SubscribeTransitionCallBack(ref)/Listen(ref) registran y responden de inmediato CurrentState(fsmRef, estado); en cada cambio los listeners reciben Transition(fsmRef, from, to). nextStateData fuera de onTransition lanza IllegalStateException.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:49-69,663-673,722-725,785-788,834-847,886-899 ; actor/src/main/scala/org/apache/pekko/routing/Listeners.scala:22-62 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:83-203 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:335-352,120-169
- **Condiciones**: Listener muerto: el envio va a dead letters (no se desuscribe).
- **Orden / concurrencia / ciclo de vida**: onTransition handlers se ejecutan en el orden de registro antes de gossip; ambos antes de actualizar currentState (F:889-894).
- **Dependencias**: AC-FSM-001.2 ; AC-RT-015
- **Equivalente Rust propuesto**: `on_transition(Fn(&S,&S,&TransitionCtx))` + `subscribe(ref)`; listeners en `BTreeSet<ActorRef>` ordenado por ActorRef **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: stay() no dispara onTransition; goto(estado actual) si (0 -> 0) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:83-90.
  - A2: SubscribeTransitionCallBack: CurrentState(fsm,0) y luego Transition(fsm,0,1), Transition(fsm,1,0) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:92-104.
  - A3: Un listener que desaparece no hace fallar a la FSM (sin mensajes extra) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:106-119.
  - A4: En onTransition `stateData`/`nextStateData` son (0,1) para goto(1).using(1) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:143-149.
  - A5: goto(1) desde 1 dispara (1,1) y Transition(fsm,1,1); en 0->1 primero el onTransition del usuario y despues el Transition al listener - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:151-166.
  - A6: stay() no genera Transition a listeners - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:168-178.
  - A7: Fuera de onTransition `nextStateData` lanza IllegalStateException (no retiene referencias) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:180-203.
  - A8: transform(...).using: el listener recibe CurrentState(0) y Transition(0,1) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:335-352.
  - A9: Listen/Deafen/UnsubscribeTransitionCallBack son mensajes FSM (no llegan a las funciones de estado); Listen tambien responde CurrentState - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:834-847; *no afirmada por spec*.
  - A10: Listeners (trait Listeners) usa `TreeSet[ActorRef]`: suscribir dos veces es idempotente; gossip envia a todos en orden del TreeSet - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Listeners.scala:40-61; *no afirmada por spec*; ListenerSpec (actor-tests/src/test/scala/org/apache/pekko/actor/routing/ListenerSpec.scala:29-70) cubre Listen/Deafen/WithListeners (ver AC-RT-015).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-003 - State timeout (StateTimeout; cancelado por cualquier mensaje; forMax; Duration.Inf cancela; setStateTimeout)

- **Contrato observable**: [contractual por spec] when(estado, stateTimeout = d) arma un timer tras cada mensaje procesado; si no llega ningun otro mensaje en d se entrega StateTimeout como evento; cualquier mensaje (o timer con nombre) cancela el timer anterior e incrementa la generacion (un TimeoutMarker de generacion vieja se descarta). forMax(d) lo sustituye para el siguiente estado; forMax(Duration.Inf) lo deshabilita.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:98-103,284-288,631,636,818-821,849-855,901-912 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:35-75,115-129 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:354-386
- **Condiciones**: forMax con duracion finita negativa no se usa: cae al timeout del estado (guard `d.length >= 0`).
- **Orden / concurrencia / ciclo de vida**: La generacion se incrementa en cada mensaje de usuario y en cada Timer valido; TimeoutMarker(gen) solo actua si gen == generation.
- **Dependencias**: AC-SCH-001 ; AC-FSM-001.1
- **Equivalente Rust propuesto**: `state_timeout` en `FsmState` + generacion `u64`; el timer usa el scheduler del sistema **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: StateTimeout llega tras ~800 ms y transita a Initial (entre 500 ms y 2 s), sin mas mensajes despues - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:35-43.
  - A2: Un mensaje (Cancel) cancela el timeout: no llega StateTimeout posterior - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:45-53.
  - A3: El timeout se cancela al detenerse el actor: no hay dead letter por StateTimeout - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:55-62.
  - A4: goto(TestStateTimeout).forMax(Duration.Inf) deshabilita el timeout del estado (400 ms sin mensaje; solo Cancel provoca la transicion) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:64-75.
  - A5: No se confunde un StateTimeout ya encolado con un timer con nombre posterior (la generacion lo descarta): Cancel recibido y transicion a Initial - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:115-129.
  - A6: forMax(Inf) en una FSM con stateTimeout 300 ms: no mas StateTimeout - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:354-386.
  - A7: Tras cada makeTransition el timeout se re-arma (tambien con stay()): Some(d>=0) -> d; marcador Max -> ninguno; otro -> stateTimeouts(estado) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:901-912; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-2, Q-X-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-004 - Timers con nombre (startSingleTimer, startTimerWithFixedDelay/AtFixedRate, setTimer deprecado, cancelTimer, isTimerActive)

- **Contrato observable**: [contractual por spec] Cada timer tiene nombre; re-crear uno con el mismo nombre cancela el anterior; los repetitivos siguen hasta cancelTimer; un timer cancelado cuyo mensaje ya estaba en el mailbox se descarta (comparacion de generacion). Un timer valido cancela el state timeout y se entrega como Event(msg, stateData). setTimer (deprecado) = startSingleTimer o AtFixedRate segun repeat.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:106-162,553-626 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:77-140 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:224-261
- **Condiciones**: Debug de timers: "setting [repeating ]timer '<name>'/<d>: <msg>" y "canceling timer '<name>'" si debugEvent (F:616-617,631-632).
- **Orden / concurrencia / ciclo de vida**: La cancelacion y la generacion garantizan "at most once tras cancelar"; los timers son de la FSM (owner).
- **Dependencias**: AC-SCH-011 ; AC-FSM-003
- **Cláusula retirada en 2.0.0 (W-01, Q-X-29)**: setTimer; evidencia actor/src/main/mima-filters/2.0.x.backwards.excludes/remove-deprecated-methods.excludes:26. No es una obligación de esta fila. La garantía la conserva: startSingleTimer, startTimerWithFixedDelay y startTimerAtFixedRate.
- **Equivalente Rust propuesto**: `start_single_timer(name, msg, delay)` etc. sobre scheduler; `HashMap<String, TimerHandle>` con generacion **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A0: Modos: `startSingleTimer` = SingleMode; `startTimerWithFixedDelay` = FixedDelayMode (`scheduleWithFixedDelay(t, t)`); `startTimerAtFixedRate` = FixedRateMode (`scheduleAtFixedRate(t, t)`); `setTimer(.., repeat)` = FixedRateMode si repeat, si no SingleMode; el primer disparo ocurre tras `timeout` y los repetitivos cada `timeout` - derivada de FSM.scala:104-149,553-613; *no afirmada por spec* en la distincion delay/rate (el spec usa `startTimerWithFixedDelay` en FSMTimingSpec:208 y `startSingleTimer`).
  - A1: Timer unico: llega Tick a ~500 ms y luego la FSM transita - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:77-86.
  - A2: Re-crear "blah" desde un handler: primer Tick luego Tock - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:88-100.
  - A3: cancelTimer("hallo") con Tock ya en el mailbox: nunca se entrega (se recibe Tick y luego un solo Tock del timer re-creado) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:102-113.
  - A4: Timer repetitivo cada 100 ms con 5 Tick y cancelTimer - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:131-140.
  - A5: Al terminar la FSM se cancelan todos los timers y el state timer (isTimerActive false, isStateTimerActive false dentro de onTermination) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:224-261.
  - A6: Mensaje de timer que es AutoReceivedMessage se envia sin envolver; los demas como Timer(name,msg,mode,gen,owner) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:141-150; *no afirmada por spec*.
  - A7: Cuando un Timer expira solo se procesa si `owner eq this && timers contains name && generation coincide`; los de modo unico se eliminan del mapa - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:822-833; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-2, Q-X-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-005 - whenUnhandled y manejo por defecto de eventos no manejados (warning + stay)

- **Contrato observable**: [contractual por spec] Si la funcion del estado no define el evento se aplica whenUnhandled; el valor por defecto loguea warning "unhandled event <valor> in state <estado>" y hace stay(). whenUnhandled(f) reemplaza el manejador (con orElse sobre el defecto); whenUnhandled(NullFunction) lo restablece al defecto.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:687-690,768-773 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:142-160 ; actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:77-83,151-154
- **Condiciones**: El texto usa toString de valor y estado.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-FSM-001.2
- **Equivalente Rust propuesto**: `when_unhandled(fn)`; defecto `log::warn!("unhandled event {:?} in state {:?}")` **Diferencias observables**: El texto del warning usa `{:?}` (Debug) en lugar de toString de Scala.
- **Aserciones**:
  - A1: Sin handler: warnings "unhandled event Tick in state TestUnhandled" y "unhandled event Unhandled(test) in state TestUnhandled" (source = path de la FSM) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:142-160.
  - A2: Tras SetHandler el Tick lo maneja el handler propio (Unhandled(Tick)); tras whenUnhandled(NullFunction) vuelve el defecto - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTimingSpec.scala:278-289,142-160.
  - A3: Handler del Lock: `log.warning("unhandled event "+msg+" in state "+stateName+" with data "+stateData)` produce exactamente 1 warning "unhandled event..." - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:77-83,151-154.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-006.1 - Terminacion: stop(), stop(reason), onTermination(StopEvent) y estado inexistente

- **Contrato observable**: [contractual por spec] stop(reason[, data]) envia las respuestas pendientes, ejecuta onTermination una vez (StopEvent(reason, estado, datos)) y detiene el actor (context.stop(self)); goto a un estado sin funcion registrada termina con Failure("Next state <s> does not exist") logueado como error.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:518-528,874-889,933-946,952-956 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:171-222
- **Condiciones**: Failure(ex: Throwable) -> log.error(ex, "terminating due to Failure"); Failure(msg: AnyRef) -> log.error(msg.toString); Normal/Shutdown no loguean (F:947-951).
- **Orden / concurrencia / ciclo de vida**: Primero replies, luego terminate (cancelar timers, onTermination), luego context.stop(self) (F:873-877).
- **Dependencias**: AC-CELL-008 ; AC-FSM-001.2
- **Equivalente Rust propuesto**: `stop(reason)`, `on_termination(Fn(StopEvent))`; razon `StopReason { Normal, Shutdown, Failure(Msg) }` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: goto(2) sin when(2): error logueado "Next state 2 does not exist" con Logging.Error(_, path, _, mensaje) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:171-187.
  - A2: onTermination recibe StopEvent(Normal, 1, "pigdog") tras stop(Normal, "pigdog") - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:209-222.
  - A3: terminate() corre solo si `currentState.stopReason.isEmpty` (una sola vez) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:933-946; *no afirmada por spec*.
  - A4: En makeTransition con estado inexistente se llama terminate(stay().withStopReason(Failure("Next state <s> does not exist"))) pero NO context.stop(self): el actor sigue vivo (la parada solo ocurre via applyState) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:887-889 vs 869-878; *no afirmada por spec* (FSMActorSpec:170-186 solo afirma el log de error y NO que el actor termine ni que siga vivo). Consecuencias leidas del codigo (resuelven la incertidumbre de Q-FSM-4 sin oraculo): `terminate` cancela y vacia timers y el state timer, fija `currentState = nextState` (el `stay()` con el nombre de estado ANTERIOR y `stopReason = Some(Failure)`), ejecuta `onTermination` una vez y NO envia las `replies` pendientes del estado destino invalido; como `currentState.stopReason` queda definido, el `terminate` de `postStop` ya no ejecuta `onTermination` de nuevo (A3) y los mensajes siguientes se siguen procesando en el estado anterior; las `replies` del `State` invalido nunca se envian. Lo que queda para el Owner no es el comportamiento (determinado por el codigo) sino si replicarlo o corregirlo (Q-FSM-4).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-4, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-006.2 - Terminacion externa: stop del actor -> StopEvent(Shutdown), timers cancelados en postStop

- **Contrato observable**: [contractual por spec] Al detenerse el actor desde fuera (system.stop) postStop ejecuta terminate con razon Shutdown: onTermination recibe StopEvent(Shutdown, estado, datos) y se cancelan todos los timers y el state timer.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:75-96,922-931,933-946 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:189-207,224-261,96-100
- **Condiciones**: postStop -> terminate(stay().withStopReason(Shutdown)) y super.postStop().
- **Orden / concurrencia / ciclo de vida**: Corre en el hilo del actor al procesar Terminate.
- **Dependencias**: AC-CELL-008 ; AC-FSM-004
- **Equivalente Rust propuesto**: implementacion en el hook post_stop del trait Fsm **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: system.stop(ref) entrega StopEvent(FSM.Shutdown, 1, null) a onTermination - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:189-207.
  - A2: Dentro de onTermination ya no hay timers activos - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:224-261.
  - A3: `bye` -> stop(FSM.Shutdown): onTermination (Shutdown, Locked, _) abre el latch - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:66-67,96-100,120-169.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-007 - LoggingFSM: log rotativo (logDepth), getLog; debug.fsm

- **Contrato observable**: [contractual por spec] Con pekko.actor.debug.fsm = on loguea (debug) cada evento procesado y cada transicion; con logDepth > 0 guarda un buffer circular de entradas LogEntry(estado, datos, evento) accesible con getLog (mas antiguas primero).
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:963-1026 ; actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:457 ; actor/src/main/resources/reference.conf:796 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:263-333
- **Condiciones**: logDepth = 0 por defecto: no hay buffer (arrays de tamano 0).
- **Orden / concurrencia / ciclo de vida**: advance() circular; `full` marca vuelta completa; getLog reordena (drop(pos) ++ take(pos)).
- **Dependencias**: AC-CFG-011 ; AC-FSM-004
- **Equivalente Rust propuesto**: `LoggingFsm` como extension del trait con `ring: Vec<Option<LogEntry>>` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Con debug.fsm: se emiten exactamente 5 mensajes debug; "processing Event(go,null) from Actor[..." ; "setting timer 't'/1500 milliseconds: Shutdown" ; "transition 1 -> 2" ; "processing Event(stop,null) from Actor[..." ; "canceling timer 't'" - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:263-313.
  - A2: logDepth = 3: getLog devuelve IndexedSeq(LogEntry(1,0,"log")); luego con count/log: (LogEntry(1,0,"log"), LogEntry(1,0,"count"), LogEntry(1,1,"log")); y rotando: (LogEntry(1,1,"log"), LogEntry(1,1,"count"), LogEntry(1,2,"log")) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:315-333.
  - A3: El formato del debug: "processing {} from {} in state {}" con {} de origen = "timer <name>" | ActorRef.toString | String (p. ej. "state timeout" para StateTimeout, FSM.scala:816) | "unknown" - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:986-995; *no afirmada por spec* (el spec solo verifica el prefijo "processing Event(go,null) from Actor[" en FSMActorSpec:291-295,299-303). "transition X -> Y" solo se emite si el nombre de estado cambia (no en goto al mismo estado ni en stay) - FSM.scala:998-1003 - y A1 lo confirma para 1 -> 2 (:296-297).
  - A4: getLog es protected; el buffer almacena el `stateName` previo al evento y el stateData del Event (anterior a la respuesta) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:997-1001,1016-1024; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-008 - transform(...) using

- **Contrato observable**: [contractual por spec] transform(f).using(g) devuelve una funcion de estado que aplica f y luego g al State resultante (g definida por parcial; el resto pasa igual).
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:530-535 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:335-352
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-FSM-001.2
- **Equivalente Rust propuesto**: combinador `transform(f).using(g)` sobre `StateFn` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: when(0)(transform { case Event("go",_) => stay() }.using { case _ => goto(1) }) hace que "go" produzca Transition(0,1) (CurrentState(0) previo) - actor-tests/src/test/scala/org/apache/pekko/actor/FSMActorSpec.scala:335-352.
  - A2: func.andThen(andThen.orElse { case x => x }) (identidad si no definida) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:531-533; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-FSM-009 - Acceso a stateName/stateData/nextStateData e initialize antes de startWith (IllegalStateException)

- **Contrato observable**: [contractual por spec] stateName/stateData lanzan IllegalStateException("You must call `startWith` before using `stateName`"/"`stateData`") si no se llamo startWith; initialize() sin startWith lanza IllegalStateException("You must call `startWith` before calling `initialize`"); nextStateData fuera de onTransition lanza IllegalStateException("nextStateData is only available during onTransition").
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/FSM.scala:700-725 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:180-203
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-FSM-002
- **Equivalente Rust propuesto**: metodos del trait Fsm que devuelven Result / panic documentado segun Q-X-5 **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: nextStateData fuera de onTransition -> IllegalStateException (el test lo captura en "failed:" vs "ok") - actor-tests/src/test/scala/org/apache/pekko/actor/FSMTransitionSpec.scala:180-203.
  - A2: Mensajes exactos de las tres excepciones - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/FSM.scala:700-725; *no afirmada por spec* (el spec solo el tipo).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar una FSM Scala/Java (AbstractFSM) con mensajes y comparar secuencias de Transition/respuestas; tiempos solo con tolerancia.
- **Decisiones**: Q-FSM-1, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-001 - Router (valor inmutable), RoutingLogic, Routee (ActorRefRoutee, ActorSelectionRoutee, NoRoutee, SeveralRoutees), Broadcast y RouterEnvelope

- **Contrato observable**: [contractual por spec] Router(logic, routees).route(msg, sender): Broadcast(m) se envia a todos los routees (SeveralRoutees) con m desenvuelto; otro mensaje elige un routee con logic.select; NoRoutee (sin routees) envia el mensaje desenvuelto a deadLetters (si el sender es InternalActorRef); cualquier RouterEnvelope se desenvuelve antes de entregar. addRoutee/removeRoutee/withRoutees devuelven un Router nuevo. Broadcast(null) lanza InvalidMessageException("[null] is not an allowed message").
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Router.scala:33-204 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:173-220 ; actor-tests/src/test/scala/org/apache/pekko/routing/ScatterGatherFirstCompletedSpec.scala:62-90 ; actor-tests/src/test/scala/org/apache/pekko/routing/BroadcastSpec.scala:33-95
- **Condiciones**: NoRoutee.send es un no-op (Router.scala:76-78). ActorSelectionRoutee.send = selection.tell.
- **Orden / concurrencia / ciclo de vida**: Todo es sincrono en el hilo del llamador; el Router es inmutable (copy-on-write); la logica puede tener estado interno (AtomicLong, etc.).
- **Dependencias**: AC-REF-002 ; AC-ASK-001.1
- **Equivalente Rust propuesto**: `struct Router { logic: Arc<dyn RoutingLogic>, routees: Vec<Routee> }`, `enum Routee { Ref(ActorRef), Selection(ActorSelection), None, Several(Vec<Routee>) }`, `struct Broadcast<M>(M)` y trait `RouterEnvelope` **Diferencias observables**: Mensajes como `Box<dyn Any + Send>` (Q-X-3); RouterEnvelope debe poder ser extendido por el usuario (ConsistentHashableEnvelope).
- **Aserciones**:
  - A1: Router(RoundRobinRoutingLogic()) usado dentro de un actor reparte 10 iteraciones x 10 hijos uniformemente (cada hijo 10 hits) y `addRoutee`/`removeRoutee` producen routers nuevos - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:173-220.
  - A2: Broadcast("end") enviado al router llega a todos los routees (los 10 hijos paran y el actor termina al quedar sin routees) - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:214-218.
  - A3: Sin routees, `route` envia el mensaje (desenvuelto) a deadLetters: `NoRoutee` + sender InternalActorRef - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Router.scala:134-139; *no afirmada por spec*.
  - A4: Broadcast se desenvuelve: SeveralRoutees(routees).send(msg, sender) con msg interno - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Router.scala:128-131; afirmada indirectamente por actor-tests/src/test/scala/org/apache/pekko/routing/BroadcastSpec.scala:35-63.
  - A5: Broadcast(null) lanza InvalidMessageException "[null] is not an allowed message" - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Router.scala:193-196; *no afirmada por spec*.
  - A6: removeRoutee(routee) usa filterNot(_ == routee): igualdad por valor (ActorRefRoutee(ref)) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Router.scala:171-183; *no afirmada por spec*.
  - A7: `Broadcast` sobre un router SIN routees no envia nada y NO va a dead letters (`SeveralRoutees(vacio).send` es un bucle vacio; el desvio a deadLetters solo ocurre cuando `logic.select` devuelve `NoRoutee`), y un `RouterEnvelope` que no es `Broadcast` (p. ej. `ConsistentHashableEnvelope`) se desenvuelve al entregar (`unwrap`) pero la logica ve el envelope - derivada de actor/src/main/scala/org/apache/pekko/routing/Router.scala:128-144; *no afirmada por spec*. Caracterizacion propuesta: router vacio + `Broadcast(1)` -> sin DeadLetter en el event stream.
  - A8: `ActorRefRoutee.send` = `ref.tell(msg, sender)` (conserva el remitente original) y `ActorSelectionRoutee.send` = `selection.tell`; `Router.withRoutees/addRoutee/removeRoutee` crean copias (`case class`, valor inmutable) - derivada de Router.scala:58-69,110-185; *no afirmada por spec* salvo la inmutabilidad observable en RoundRobinSpec:163-210 (A1).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-1, Q-X-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-002 - RouterConfig / Pool / Group / CustomRouterConfig; estrategia por defecto del Pool (escala siempre), routerDispatcher, withFallback

- **Contrato observable**: [contractual por spec] RouterConfig define createRouter, routerDispatcher, mensajes de gestion y verifyConfig. Pool crea nrOfInstances hijos (usePoolDispatcher opcional con pool-dispatcher) y su supervisorStrategy por defecto es OneForOne(Escalate) para todo; Group enruta a paths via ActorSelection. withFallback (overrideUnsetConfig) hereda supervisorStrategy y resizer del otro si el propio es el valor por defecto/vacio.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:52-278 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:147-204 ; actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:139-175
- **Condiciones**: isManagementMessage: AutoReceivedMessage | Terminated | RouterManagementMesssage (RouterConfig.scala:82-85).
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-RT-001 ; AC-SUP-001
- **Equivalente Rust propuesto**: trait `RouterConfig`, `trait Pool: RouterConfig`, `trait Group: RouterConfig`, `fn with_fallback(self, other) -> Self` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: RoundRobinPool(1, supervisorStrategy = escalator): al matar al routee el supervisor ve ActorKilledException - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:147-161; igual con .withSupervisorStrategy - :163-170.
  - A2: FromConfig.withSupervisorStrategy(escalator) tambien aplica - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:172-183.
  - A3: Estrategia por defecto: ante excepcion del routee se escala al padre, que reinicia: los 3 routees reciben postRestart ("restarted" x3) - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:185-204.
  - A4: RouterConfig se recoge de Props (RoundRobinPool(12)) o config (RandomPool(4, usePoolDispatcher = true)) o routees.paths (RandomGroup) - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:141-157.
  - A5: overrideUnsetConfig: si otra es NoRouter se queda con la propia; si es Pool y la propia usa la estrategia por defecto toma la del otro; igual con resizer vacio - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:114-139; *no afirmada por spec*.
  - A6: Pool.stopRouterWhenAllRouteesRemoved = resizer.isEmpty; routingLogicController por defecto None - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:74,89,249; *no afirmada por spec*.
  - A7: Pool.newRoutee crea el hijo con context.actorOf y, con usePoolDispatcher, usa el dispatcher "pekko.actor.deployment.<path>.pool-dispatcher" - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:211-223; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-1, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-003.1 - Actor router (RoutedActorCell/RoutedActorRef): ruteo en el hilo del emisor, creacion de routees en start y mensajes de gestion

- **Contrato observable**: [contractual por spec] Un router pool/group es un actor cuyo mailbox solo recibe mensajes de gestion; el resto se rutea sincronamente en el hilo del emisor (RoutedActorCell.sendMessage -> router.route). Los routees de un pool se crean en start() antes del primer mensaje y los routees pueden enviar mensajes al router padre durante su construccion.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:48-152 ; actor/src/main/scala/org/apache/pekko/routing/RoutedActorRef.scala:38-65 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RouteeCreationSpec.scala:29-59 ; actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:206-216
- **Condiciones**: RouterActor lanza ActorInitializationException("Router actor can only be used in RoutedActorRef, not in <clase>") si el contexto no es RoutedActorCell (RoutedActorCell.scala:160-164).
- **Orden / concurrencia / ciclo de vida**: El estado del router (_router) es @volatile y solo se actualiza desde el actor del router (add/remove) pero se lee desde cualquier hilo emisor.
- **Dependencias**: AC-CELL-001 ; AC-RT-002
- **Equivalente Rust propuesto**: `RoutedActorCell`: `ArcSwap<Router>` + enrutamiento en `tell` sin pasar por mailbox **Diferencias observables**: El ruteo en el hilo del emisor requiere un puntero atomico al Router (copia inmutable) y una ruta de envio que se salte el mailbox del router.
- **Aserciones**:
  - A1: 100 routees creados por un RoundRobinPool son visibles via actorSelection(self.path) durante su constructor - actor-tests/src/test/scala/org/apache/pekko/routing/RouteeCreationSpec.scala:29-42.
  - A2: Un routee puede enviar a context.parent durante su construccion y el router rutea ese mensaje a un routee: N "two" - actor-tests/src/test/scala/org/apache/pekko/routing/RouteeCreationSpec.scala:44-59.
  - A3: context.actorOf(RoundRobinPool(2).props(..)) dentro de un actor arranca en linea y responde - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:206-216.
  - A4: sendMessage: si es mensaje de gestion va al mailbox del router; si no router.route(envelope.message, envelope.sender) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:145-150; *no afirmada por spec*.
  - A5: start(): _router = createRouter; para Pool nrOfInstances > 0 -> addRoutees(newRoutee x n); para Group paths no vacios -> routeeFor(path); luego preSuperStart y super.start - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:114-130; *no afirmada por spec*.
- **Oraculo**: no aplica: comportamiento de concurrencia/ciclo de vida; se valida con specs portados.
- **Decisiones**: Q-RT-2, Q-X-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-003.2 - Mensajes de gestion del router: GetRoutees, AddRoutee, RemoveRoutee, AdjustPoolSize (+ Routees)

- **Contrato observable**: [contractual por spec] GetRoutees responde Routees(routees); AddRoutee agrega (y vigila) un routee; RemoveRoutee lo quita y detiene al hijo; AdjustPoolSize(+n) crea n routees, (-n) elimina los ultimos n y detiene a esos hijos (solo pools).
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:63-112,157-218 ; actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:389-457 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:111-127 ; actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:112-126
- **Condiciones**: AddRoutee/RemoveRoutee con ActorRefRoutee hacen watch/unwatch; otros Routee no.
- **Orden / concurrencia / ciclo de vida**: Se procesan en el mailbox del router (son mensajes de gestion).
- **Dependencias**: AC-RT-003.1
- **Equivalente Rust propuesto**: enum `RouterManagement { GetRoutees, AddRoutee(Routee), RemoveRoutee(Routee), AdjustPoolSize(i32) }` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: RoundRobinPool(3): GetRoutees=3; AdjustPoolSize(+4) -> 7; AdjustPoolSize(-2) -> 5 - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:111-120.
  - A2: AddRoutee(ActorSelectionRoutee(...)) -> 6; RemoveRoutee(other) -> 5 - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:122-126.
  - A3: FromConfig con nr-of-instances=3 -> GetRoutees.size == 3; con RoundRobinPool(2) y deployment 3 -> tambien 3 (la config manda) - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:112-126.
  - A4: removeRoutees(..., stopChild = true) detiene al hijo con PoisonPill diferido 100 ms - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:101-112; *no afirmada por spec*.
  - A5: AdjustPoolSize negativo elimina `currentRoutees.drop(len + change)` (los ultimos) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:212-215; *no afirmada por spec*.
  - A6: `RemoveRoutee` y `Terminated` ejecutan `stopIfAllRouteesRemoved`, pero `AdjustPoolSize` NO: un pool reducido a 0 con `AdjustPoolSize(-n)` sigue vivo (sin routees) - derivada de RoutedActorCell.scala:175-180,205-216; *no afirmada por spec*. Cualquier otro mensaje de gestion no reconocido se reenvia a `routingLogicController` si existe (por defecto `None`, `RouterConfig.routingLogicController` :76; solo lo usa cluster) - RoutedActorCell.scala:166-168,181-182.
- **Oraculo**: oraculo: viable (jshell): GetRoutees/AdjustPoolSize observables en tamano.
- **Decisiones**: Q-RT-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-003.3 - Routees terminados: evictarlos y detener el router al quedar vacio (salvo con resizer)

- **Contrato observable**: [contractual por spec] Un routee terminado se elimina del router (Terminated); un pool sin resizer se detiene cuando no le quedan routees; con resizer no se detiene. (Corregido en la auditoria 2026-10-31: se retira la afirmacion "PoisonPill al router lo detiene y detiene a sus hijos"; `PoisonPill` es `AutoReceivedMessage` y por tanto mensaje de gestion que va al mailbox del router, pero la parada es comportamiento generico de ActorCell/AC-CELL, no del router, y RoutingSpec no la afirma.) `RouterActor.preRestart` esta vacio: un reinicio del router no destruye a sus routees (RoutedActorCell.scala:189-191).
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:168-190 ; actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:249 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:66-110
- **Condiciones**: Terminated(child) -> removeRoutee(ActorRefRoutee(child), stopChild = false).
- **Orden / concurrencia / ciclo de vida**: Evicion asincrona: el siguiente mensaje tras el Terminated ya no llega al muerto (awaitCond en el test).
- **Dependencias**: AC-RT-003.1 ; AC-DW-001
- **Equivalente Rust propuesto**: RouterActor recibe Terminated(ref) -> remove_routee y `stop_if_all_removed` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Tras detener c2 el router sigue repartiendo solo a c1; al detener c1 el router termina (existenceConfirmed) - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:68-88.
  - A2: Con resizer (RoundRobinPool(0, resizer = Some(..))) el router NO termina aunque los routees mueran (2 s sin Terminated) - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:90-110.
  - A3: stopIfAllRouteesRemoved: `routees.isEmpty && routerConfig.stopRouterWhenAllRouteesRemoved` -> context.stop(self) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RoutedActorCell.scala:183-185; *no afirmada por spec*.
- **Oraculo**: no aplica: ciclo de vida/temporal.
- **Decisiones**: Q-RT-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-004 - FromConfig / NoRouter y precedencia deployment vs codigo

- **Contrato observable**: [contractual por spec] FromConfig exige una entrada de deployment (si no ConfigurationException "Configuration missing for router [<path>] in 'pekko.actor.deployment' section."); la config manda sobre Props (nr-of-instances, router); NoRouter es el defecto neutro (rutea a un unico actor). Deploy.withFallback: el deployment de config pisa al de codigo.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:281-382 ; actor/src/main/scala/org/apache/pekko/actor/Deployer.scala:233-290 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:141-211 ; actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:112-126,222-257
- **Condiciones**: FromConfig.verifyConfig lanza ConfigurationException; nrOfInstances de FromConfig = 0.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CFG-012 ; AC-CFG-014 ; AC-RT-016
- **Equivalente Rust propuesto**: `FromConfig`, `NoRouter` como RouterConfig; `Deployer::lookup(path)` + `router.type-mapping` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: FromConfig.props(...) sin entrada ("routerNotDefined") lanza ConfigurationException cuyo mensaje incluye el nombre - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:239-244.
  - A2: FromConfig() sin nombre configurado lanza ConfigurationException - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:175-179.
  - A3: Configuracion externa `router = round-robin-pool` en deployment funciona con FromConfig - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:246-257.
  - A4: Config pisa codigo: RoundRobinPool(12) en Props con deployment random-pool(4) -> RandomPool(4, usePoolDispatcher = true) - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:147-151,167-173.
  - A5: Props con RoundRobinPool(12) sin deployment queda RoundRobinPool(12) - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:141-145,159-165.
  - A6: El patron "/weird/*" (nr-of-instances=2) no se aplica a los routees de /weird (nr 3): se crean exactamente 3 routees con paths /user/weird/$a, $b, $c y no llegan mas refs en 1 s - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:181-188.
  - A7: NoRouter.props(routeeProps) entrega mensajes al unico routee en orden ("hello","end") - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:222-235.
  - A8: FromConfig.createRouter/createRouterActor lanzan UnsupportedOperationException("FromConfig must not create Router"/"...RouterActor"); NoRouter igual ("NoRouter has no Router", "NoRouter must not create RouterActor", "NoRouter has no dispatcher") - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RouterConfig.scala:313-323,364-373; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-3, Q-X-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-005 - RoundRobin (logic, pool, group)

- **Contrato observable**: [contractual por spec] Reparte cada mensaje al siguiente routee en orden ciclico con un contador atomico compartido por el router (indice = contador % tamano, sin routees -> NoRoutee). Pool y Group (por paths) con la misma logica.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/RoundRobin.scala:29-173 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:34-220
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: Un solo AtomicLong por logica (compartido entre hilos emisores): la distribucion es estricta en secuencia de llamadas.
- **Dependencias**: AC-RT-003.1
- **Equivalente Rust propuesto**: `RoundRobinRoutingLogic { next: AtomicU64 }` + `RoundRobinPool`/`RoundRobinGroup` **Diferencias observables**: Con contador u64 el desbordamiento no ocurre en la practica; el comportamiento negativo de Scala (Long) no es observable.
- **Aserciones**:
  - A1: Pool: un pool de 5 se detiene (stopLatch) con system.stop - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:36-59.
  - A2: Pool: 10 routees, 100 mensajes (iterationCount x connectionCount) -> cada routee recibe exactamente 10 y se crean 10 instancias - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:61-88.
  - A3: Broadcast("hello") llega a los 5 routees - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:90-109.
  - A4: Group: 10 destinos por path, 100 mensajes -> 10 c/u - actor-tests/src/test/scala/org/apache/pekko/routing/RoundRobinSpec.scala:140-170.
  - A5: select: `routees(if (index < 0) size + index else index)` con index = next.getAndIncrement % size; sin routees -> NoRoutee - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/RoundRobin.scala:42-47; *no afirmada por spec* (negativo por desbordamiento).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-006 - Random (logic, pool, group)

- **Contrato observable**: [contractual por spec] Elige un routee al azar con ThreadLocalRandom (nextInt(size)); sin routees -> NoRoutee.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Random.scala:29-164 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/RandomSpec.scala:28-112
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: Aleatorio, sin garantias.
- **Dependencias**: AC-RT-003.1
- **Equivalente Rust propuesto**: `RandomRoutingLogic` con `rand::thread_rng()` (rng inyectable para tests) **Diferencias observables**: La secuencia aleatoria no es reproducible con Pekko; la prueba es estadistica.
- **Aserciones**:
  - A1: Pool de 7: 5 mensajes "hello" responden "world" y system.stop detiene a los 7 - actor-tests/src/test/scala/org/apache/pekko/routing/RandomSpec.scala:30-55.
  - A2: Pool de 10, 1000 mensajes: cada routee recibe > 0 y la suma es 1000; se crean 10 instancias - actor-tests/src/test/scala/org/apache/pekko/routing/RandomSpec.scala:57-90.
  - A3: Broadcast("hello") llega a los 6 routees - actor-tests/src/test/scala/org/apache/pekko/routing/RandomSpec.scala:92-111.
- **Oraculo**: no aplica: aleatorio, no determinista (comparable solo estadisticamente).
- **Decisiones**: Q-RT-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-007 - Broadcast (pool, group)

- **Contrato observable**: [contractual por spec] BroadcastRoutingLogic.select devuelve SeveralRoutees(todos los routees): cada mensaje se envia a todos, con ask devolviendo respuestas a la ref temporal (varias respuestas, solo la primera completa el ask).
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Broadcast.scala:27-162 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/BroadcastSpec.scala:33-95
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: Entrega a todos en el orden de routees.
- **Dependencias**: AC-RT-001
- **Equivalente Rust propuesto**: `BroadcastRoutingLogic`; pool y group **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: BroadcastGroup(paths): `routedActor ! 1` suma 1 en ambos destinos - actor-tests/src/test/scala/org/apache/pekko/routing/BroadcastSpec.scala:35-63.
  - A2: Con `?` los dos reciben el mensaje (solo uno responde "ack") - actor-tests/src/test/scala/org/apache/pekko/routing/BroadcastSpec.scala:65-95.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-008 - SmallestMailbox (pool)

- **Contrato observable**: [contractual por spec] Elige el routee no suspendido con menos mensajes: score 0 (ocioso y sin mensajes) gana al instante; luego vacios, luego menor mailbox (segunda pasada profunda); desconocidos/suspendidos/no locales tienen prioridad menor; si el elegido esta terminado elige al azar. Requiere introspeccion del mailbox.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/SmallestMailbox.scala:31-242 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/SmallestMailboxSpec.scala:26-75
- **Condiciones**: Sin routees -> NoRoutee.
- **Orden / concurrencia / ciclo de vida**: Lecturas de estado del mailbox son carreras inevitables (comentario del codigo "Race between hasMessages and numberOfMessages").
- **Dependencias**: AC-MBX-019 ; AC-RT-003.1
- **Equivalente Rust propuesto**: `SmallestMailboxRoutingLogic` que usa `ActorCellView { is_processing, has_messages, number_of_messages, is_suspended }` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Con un routee ocupado (esperando un latch) los siguientes tres mensajes van a routees distintos al ocupado - actor-tests/src/test/scala/org/apache/pekko/routing/SmallestMailboxSpec.scala:28-74.
  - A2: selectNext (corregido): score = (procesando ? 1 : 0) + (sin mensajes ? 0 : (n>0 && segunda pasada ? n : MaxValue-3)) con n = numberOfMessages solo consultado en la segunda pasada (`deep`); suspendido = MaxValue-1; score 0 gana al instante; en caso contrario gana el menor tras 2 pasadas completas y, si el elegido esta terminado, se devuelve un routee al azar (`ThreadLocalRandom`) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/SmallestMailbox.scala:64-93; *no afirmada por spec*. `isProcessingMessage` = `mailbox.isScheduled && currentMessage != null`; `isSuspended` es `true` para celdas que no son `ActorCell` (:135-141); los metodos son `protected` y extensibles (:96-153).
  - A3: Routees que no son `ActorRefRoutee` con `ActorRefWithCell` (ActorSelectionRoutee, remotos): `isSuspended`/`isProcessingMessage`/`hasMessages` devuelven false y `numberOfMessages` 0, es decir score 0 = GANAN AL INSTANTE en cuanto aparecen en la primera pasada (corregido: el texto anterior decia "score por defecto" sin precisar que es el mejor posible, contra el comentario del codigo que los llama "lowest priority"; el codigo es el que manda) - derivada de SmallestMailbox.scala:108-153; *no afirmada por spec*.
- **Oraculo**: no aplica: depende de timing/estado del mailbox.
- **Decisiones**: Q-RT-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-009.1 - ConsistentHashing: seleccion por clave (hashMapping, ConsistentHashable, ConsistentHashableEnvelope), virtual-nodes-factor

- **Contrato observable**: [contractual por spec] La clave se obtiene de hashMapping (funcion parcial del pool) o de ConsistentHashable.consistentHashKey (ConsistentHashableEnvelope lo implementa); la misma clave va al mismo routee mientras no cambien los routees; sin clave se loguea warning y NoRoutee; la clave String/Array[Byte] se hashea directo, otras se serializan. virtual-nodes-factor viene de config (default.virtual-nodes-factor = 10) si el valor es 0.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/ConsistentHashing.scala:36-260,443-457 ; actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:475-485 (DefaultVirtualNodesFactor) ; actor/src/main/resources/reference.conf:211-214 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ConsistentHashingRouterSpec.scala:76-121
- **Condiciones**: Si virtualNodesFactor == 0 usa system.settings.DefaultVirtualNodesFactor. Nodo hasheado = ConsistentRoutee.toString (path con direccion completa; Selection: anchorPath + pathString).
- **Orden / concurrencia / ciclo de vida**: Lectura sin locks con AtomicReference.
- **Dependencias**: AC-RT-003.1 ; AC-SER-001
- **Equivalente Rust propuesto**: `ConsistentHashingRoutingLogic` con clave `HashKey { Bytes(Vec<u8>), Str(String), Other(...)}` y trait `ConsistentHashable` **Diferencias observables**: Para claves que no son String/bytes, Pekko usa SerializationExtension (Java serialization en el test): las posiciones de anillo difieren si no se replica; ver Q-RT-5.
- **Aserciones**:
  - A1: ConsistentHashingPool desde config con virtual-nodes-factor = 17: 3 routees - actor-tests/src/test/scala/org/apache/pekko/routing/ConsistentHashingRouterSpec.scala:76-79.
  - A2: Msg("a") y ConsistentHashableEnvelope("AA", hashKey "a") van al mismo destino; idem con claves 17 (Int) y MsgKey("c") (case class serializada) - actor-tests/src/test/scala/org/apache/pekko/routing/ConsistentHashingRouterSpec.scala:81-96.
  - A3: Con hashMapping propio ({case Msg2(key,_) => key}) los Msg2 y los envelopes con la misma clave van al mismo destino - actor-tests/src/test/scala/org/apache/pekko/routing/ConsistentHashingRouterSpec.scala:98-121.
  - A4: Mensaje sin clave: warning "Message [<clase>] must be handled by hashMapping, or implement [..ConsistentHashable] or be wrapped in [..ConsistentHashableEnvelope]" y NoRoutee - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/ConsistentHashing.scala (select, bloque `case _ =>`); *no afirmada por spec*.
  - A5: Cualquier fallo al calcular (serializacion) -> warning "Couldn't route message with consistent hash key [{}] due to [{}]" y NoRoutee - derivada del codigo (idem); *no afirmada por spec*.
  - A6: El ConsistentHash se recalcula solo si cambia la identidad/contenido de routees (consistentHashRef CAS) - derivada del codigo (idem); *no afirmada por spec*.
  - A7: Precedencia de la clave: primero `hashMapping` (si esta definido para el mensaje), despues `ConsistentHashable.consistentHashKey`; el resultado de `hashMapping` puede ser `String`, `Array[Byte]` u otro `AnyRef` (este ultimo se serializa con `SerializationExtension`). Si `selfAddress` (defaultAddress del sistema) aun no esta disponible lanza `IllegalStateException("defaultAddress not available yet")` DENTRO del `try` de `target`: se registra el warning de A5 y el mensaje se descarta (NoRoutee), reintentando en el siguiente - derivada de actor/src/main/scala/org/apache/pekko/routing/ConsistentHashing.scala:170-182,226-260; *no afirmada por spec*.
- **Oraculo**: oraculo: viable con claves String/bytes: comparar el routee elegido y las posiciones del anillo contra pekko-actor oficial.
- **Decisiones**: Q-RT-5, Q-X-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-009.2 - ConsistentHash (anillo con nodos virtuales)

- **Contrato observable**: [contractual por spec] ConsistentHash[T](nodes, virtualNodesFactor>=1): para cada nodo, hash(nodo.toString) y virtualNodesFactor posiciones = finalizeHash(extendHash(startHash(nodeHash), vnode, magicA, magicB)); nodeFor(key) busca por busqueda binaria la primera posicion >= hash(key) con vuelta al principio; :+ y :- agregan/quitan.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/ConsistentHash.scala:34-250 ; tests: - (sin spec dedicado; cubierto indirectamente por actor-tests/src/test/scala/org/apache/pekko/routing/ConsistentHashingRouterSpec.scala:81-121)
- **Condiciones**: Orden de enteros con signo (Int de 32 bits) en el anillo.
- **Orden / concurrencia / ciclo de vida**: Estructura inmutable.
- **Dependencias**: AC-RT-009.3
- **Equivalente Rust propuesto**: `ConsistentHash<T>` con `BTreeMap<i32, T>` y `nodeFor(&[u8]|&str)` **Diferencias observables**: Debe usar enteros i32 con complemento a dos para que el orden del anillo coincida.
- **Aserciones**:
  - A1: virtualNodesFactor < 1 lanza IllegalArgumentException("virtualNodesFactor must be >= 1") - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/ConsistentHash.scala:43; *no afirmada por spec*.
  - A2: nodeFor en anillo vacio lanza IllegalStateException("Can't get node for [%s] from an empty node ring") - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/ConsistentHash.scala:109-124; *no afirmada por spec*.
  - A3: idx(i): exacto -> i; si no j = abs(i+1), si j >= largo -> 0 - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/ConsistentHash.scala:95-102; *no afirmada por spec*.
  - A4: Las posiciones colisionadas se resuelven por SortedMap (ultimo insertado gana) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/ConsistentHash.scala:134-181; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell): `ConsistentHash.create(nodes, vnodes).nodeFor(key)` es API publica comparable con pekko-actor oficial.
- **Decisiones**: Q-RT-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-009.3 - MurmurHash (variante Pekko): startHash/extendHash/finalizeHash, arrayHash, stringHash, symmetricHash

- **Contrato observable**: [contractual por spec] Funciones de hash MurmurHash3 especificas de Pekko con constantes fijas (visibleMagic 0x971E137B, hiddenMagicA 0x95543787, hiddenMagicB 0x2AD7EB25, mixers, seeds) usadas por ConsistentHash; stringHash toma pares de chars en 32 bits; arrayHash usa .## de cada elemento.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/MurmurHash.scala:47-162 ; tests: - (sin spec dedicado en actor-tests)
- **Condiciones**: Aritmetica de 32 bits con signo y desbordamiento.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: -
- **Equivalente Rust propuesto**: modulo `murmur_hash` con las mismas constantes y aritmetica `wrapping` i32 **Diferencias observables**: stringHash de Rust debe trabajar sobre `encode_utf16`; los hashes son exactos o la distribucion difiere de Pekko.
- **Aserciones**:
  - A1: startHash(seed) = seed ^ visibleMagic; extendHash(h, v, a, b) = (h ^ rotl(v*a, 11) * b) * 3 + visibleMixer; finalizeHash aplica la mezcla fmix32 con 0x85EBCA6B/0xC2B2AE35 - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/MurmurHash.scala:72-106; *no afirmada por spec*.
  - A2: stringHash(s): h0 = startHash(len * 0xF7CA7FD2); pares (c0<<16)+c1 con magics rotativos (nextMagic = magic*5 + mixer); caracter impar final con extendHash - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/MurmurHash.scala:124-138; *no afirmada por spec*.
  - A3: arrayHash(bytes): h0 = startHash(len * 0x3C074A61), elemento = byte con signo (`.##` de Byte), magics rotativos - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/MurmurHash.scala:109-121; *no afirmada por spec*.
  - A4: chars se interpretan como UTF-16 code units (Java String): hay que iterar unidades UTF-16, no bytes UTF-8 - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/MurmurHash.scala:130-136; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell): `MurmurHash.stringHash/arrayHash` son `public`; comparar valores exactos con pekko-actor oficial.
- **Decisiones**: Q-RT-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-010 - ScatterGatherFirstCompleted (pool, group, within)

- **Contrato observable**: [contractual por spec] Envia el mensaje a todos los routees con ask(timeout = within) y responde al sender con la primera respuesta (ok o fallo, via pipeTo -> Status.Failure en fallo); sin routees responde de inmediato con Status.Failure(TimeoutException("Timeout due to no routees")).
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/ScatterGatherFirstCompleted.scala:45-233 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ScatterGatherFirstCompletedSpec.scala:60-116
- **Condiciones**: Routees que no son ActorRefRoutee/ActorSelectionRoutee se ignoran.
- **Orden / concurrencia / ciclo de vida**: Los asks se envian en secuencia a todos; gana la primera completion de la promesa.
- **Dependencias**: AC-ASK-001.1 ; AC-ASK-006
- **Equivalente Rust propuesto**: `ScatterGatherFirstCompletedRoutingLogic { within }`; pool/group **Diferencias observables**: El tipo de fallo al vencer `within` es el AskTimeoutException del primer ask (message de ask), no uno propio.
- **Aserciones**:
  - A1: Group con Broadcast(1) y Broadcast("end") suma 1 en ambos destinos - actor-tests/src/test/scala/org/apache/pekko/routing/ScatterGatherFirstCompletedSpec.scala:62-90.
  - A2: Si un actor se detuvo, la respuesta del otro llega (14) - actor-tests/src/test/scala/org/apache/pekko/routing/ScatterGatherFirstCompletedSpec.scala:92-101.
  - A3: Pool con nrOfInstances = 0: el sender recibe Status.Failure con causa de clase TimeoutException en <2 s - actor-tests/src/test/scala/org/apache/pekko/routing/ScatterGatherFirstCompletedSpec.scala:108-114.
  - A4: Texto de la excepcion para el caso sin routees: "Timeout due to no routees" - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/ScatterGatherFirstCompleted.scala:62; *no afirmada por spec* (Scaladoc dice AskTimeoutException: Q-RT-6).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-6, Q-ASK-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-011 - TailChopping (pool, group, interval, within)

- **Contrato observable**: [contractual por spec] Baraja los routees; envia el mensaje al primero (ask) y cada `interval` al siguiente hasta recibir una respuesta, agotar routees o vencer `within` (AskTimeoutException); responde al sender con la primera respuesta.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/TailChopping.scala:60-308 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/TailChoppingSpec.scala:58-135
- **Condiciones**: Sin routees -> NoRoutee.
- **Orden / concurrencia / ciclo de vida**: scheduleWithFixedDelay(0, interval); idx por AtomicInteger; cancela timers al completar.
- **Dependencias**: AC-ASK-001.1 ; AC-SCH-001
- **Equivalente Rust propuesto**: `TailChoppingRoutingLogic { within, interval }` con scheduler **Diferencias observables**: El texto con defecto de formato se replica solo si el Owner lo decide (Q-RT-6).
- **Aserciones**:
  - A1: Group con Broadcast(1)/Broadcast("end") suma 1 en ambos - actor-tests/src/test/scala/org/apache/pekko/routing/TailChoppingSpec.scala:60-88.
  - A2: Con interval=50 ms y routee 1 lento (1 ms de sleep): se obtiene "ack" y entre ambos routees exactamente uno recibe 1 vez y el otro (1,1) - actor-tests/src/test/scala/org/apache/pekko/routing/TailChoppingSpec.scala:90-103.
  - A3: Si nadie responde en `within` (300 ms vs 500 ms de cada routee): Failure(AskTimeoutException) y ambos recibieron 1 mensaje - actor-tests/src/test/scala/org/apache/pekko/routing/TailChoppingSpec.scala:105-121.
  - A4: Responde lo antes posible: routee 1 (1 s) responde "ack" antes que el 2 (4 s) con interval 100 ms - actor-tests/src/test/scala/org/apache/pekko/routing/TailChoppingSpec.scala:123-135.
  - A5: Mensaje del AskTimeoutException del propio router: "Ask timed out on [<sender>] after [<within>.toMillis} ms]" (literal con la llave sobrante; el codigo interpola `$within.toMillis}`) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/TailChopping.scala:104-105; *no afirmada por spec* (Q-RT-6).
- **Oraculo**: no aplica: depende de timing; el texto del error es comparable.
- **Decisiones**: Q-RT-6
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-012 - BalancingPool

- **Contrato observable**: [contractual por spec] Todos los routees comparten un mailbox (BalancingDispatcher registrado por pool con id "BalancingPool-<path normalizado>"); el reparto lo hace el dispatcher, el RoutingLogic siempre devuelve routees.head; funciona con nombres anonimos ($a) y codificados (%). No admite resizer.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Balancing.scala:43-179 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/BalancingSpec.scala:134-179 (primeros tests en `pending`) ; actor-tests/src/test/scala/org/apache/pekko/actor/dispatch/DispatchersSpec.scala:293
- **Condiciones**: withFallback hereda supervisorStrategy como un Pool normal.
- **Orden / concurrencia / ciclo de vida**: Dependiente del dispatcher; el spec upstream desactivado indica inestabilidad de timing.
- **Dependencias**: AC-DSP-012 ; AC-RT-003.1
- **Equivalente Rust propuesto**: `BalancingPool` + dispatcher de cola compartida (work-stealing/mailbox comun) **Diferencias observables**: Sin dispatcher dedicado en tokio, la cola compartida es un canal multiconsumidor propio.
- **Aserciones**:
  - A1: Los 3 tests de reparto (programatico, config, override) estan en `pending` en upstream (FIXME flaky akka/akka#30860): NO hay aserciones vigentes - actor-tests/src/test/scala/org/apache/pekko/routing/BalancingSpec.scala:134-166.
  - A2: Funciona con nombre anonimo: `invalidConfigKeyChars` ($ @ :) reemplazados por "_" en el dispatcher-id - actor-tests/src/test/scala/org/apache/pekko/routing/BalancingSpec.scala:168-172 ; codigo actor/src/main/scala/org/apache/pekko/routing/Balancing.scala:117-124,177-179.
  - A3: Con nombre codificado ("abc%C3%A5...") funciona (% es valido en claves de config) - actor-tests/src/test/scala/org/apache/pekko/routing/BalancingSpec.scala:174-179.
  - A4: Forma del reparto (derivada del test pending): 100 mensajes, un routee desbloqueado atiende todos salvo poolSize-1; los demas esperan - derivada de actor-tests/src/test/scala/org/apache/pekko/routing/BalancingSpec.scala:100-132; *no afirmada por spec vigente (pending)*.
  - A5: newRoutee registra BalancingDispatcherConfigurator si no existe, con config "pekko.actor.deployment.<path>.pool-dispatcher" - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Balancing.scala:117-144; *no afirmada por spec*.
- **Oraculo**: no aplica: comportamiento de concurrencia no determinista (spec upstream pending).
- **Decisiones**: Q-RT-7
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-013.1 - DefaultResizer: capacidad (rampup/backoff), cotas y validaciones

- **Contrato observable**: [contractual por spec] capacity = delta ajustada a [lowerBound, upperBound]; delta = rampup + backoff: rampup = 0 si pressure < capacity, si no ceil(rampupRate * capacity); backoff = floor(-backoffRate * capacity) si backoffThreshold > 0 && backoffRate > 0 && capacity > 0 && pressure/capacity < backoffThreshold, si no 0. isTimeForResize(counter) = counter % messagesPerResize == 0.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:152-275 ; actor/src/main/resources/reference.conf:239-287 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:104-135
- **Condiciones**: Defaults: lowerBound=1, upperBound=10, pressureThreshold=1, rampupRate=0.2, backoffThreshold=0.3, backoffRate=0.1, messagesPerResize=10 (Resizer.scala:139-146).
- **Orden / concurrencia / ciclo de vida**: n/a: funciones puras.
- **Dependencias**: AC-RT-003.1
- **Equivalente Rust propuesto**: `DefaultResizer { lower_bound, upper_bound, pressure_threshold, rampup_rate, backoff_threshold, backoff_rate, messages_per_resize }` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: capacity(Vector.empty) con lowerBound=2 -> 2; con 4 routees ocupados a upperBound -> 0 - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:106-116.
  - A2: rampup(pressure=9, capacity=10) = 0; (5,5) = 1; (6,6) = 2 con rampupRate 0.2 - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:118-124.
  - A3: backoff con threshold 0.3 y rate 0.1: (10,10)=0, (4,10)=0, (3,10)=0, (2,10)=-1, (0,10)=-1, (1,9)=-1, (0,9)=-1 - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:126-135.
  - A4: Validaciones (IllegalArgumentException): "lowerBound must be >= 0, was: [%s]", "upperBound must be >= 0, was: [%s]", "upperBound must be >= lowerBound, was: [%s] < [%s]", "rampupRate must be >= 0.0, was [%s]", "backoffThreshold must be <= 1.0, was [%s]", "backoffRate must be >= 0.0, was [%s]", "messagesPerResize must be > 0, was [%s]" - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:167-177; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell): DefaultResizer.rampup/backoff/capacity son publicas.
- **Decisiones**: Q-RT-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-013.2 - DefaultResizer: pressure (routees ocupados) y mecanica de resize del pool (ResizablePoolCell)

- **Contrato observable**: [contractual por spec] pressure cuenta routees ocupados segun pressureThreshold: 1 -> mailbox planificado y con mensajes; <1 -> planificado y procesando mensaje; >1 -> numberOfMessages >= umbral. ResizablePoolCell evalua isTimeForResize en cada mensaje (contador atomico) y, si toca y no hay un resize en curso, encola un mensaje Resize de gestion; ademas hace un resize inicial en start.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:222-242,280-378 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:138-289
- **Condiciones**: Para routees no ActorRefWithCell la presion es false; para celdas no ActorCell: threshold<1 -> true (no iniciadas ocupadas).
- **Orden / concurrencia / ciclo de vida**: resize se ejecuta como mensaje de gestion en el actor del router (secuencial con Add/Remove).
- **Dependencias**: AC-RT-013.1 ; AC-RT-003.3 ; AC-MBX-019
- **Equivalente Rust propuesto**: `ResizablePoolCell` con `AtomicU64` contador y `AtomicBool` resize_in_progress **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Programatico: `RoundRobinPool(nrOfInstances = 0, resizer)` tras iniciar tiene 2 routees - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:138-153.
  - A2: En configuracion (resizer.enabled) tambien - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:154-166.
  - A3: Crece bajo presion: el primer mensaje crea lowerBound; 2 mensajes mas no disparan; muchos mas llegan a upperBound (rampupRate 0.1, backoffRate 0.0, pressureThreshold 1) - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:168-213.
  - A4: Backoff: con rampupRate 1.0, backoffRate 1.0, backoffThreshold 0.40 el pool decrece al quitar presion (z > 2) - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:215-288.
  - A5: Resize: requestedCapacity > 0 -> addRoutees; < 0 -> removeRoutees(ultimos, stopChild = true); `resizeInProgress` en finally - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:311-326; *no afirmada por spec*.
  - A6: Un Resizer personalizado con isTimeForResize(counter == 0) y resize=2/3 usa solo el primer mensaje/inicio - actor-tests/src/test/scala/org/apache/pekko/routing/RoutingSpec.scala:90-110,128-145.
- **Oraculo**: no aplica: dependiente del estado del mailbox y timing.
- **Decisiones**: Q-RT-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-013.3 - Resizer.fromConfig: seleccion DefaultResizer vs OptimalSizeExploringResizer, exclusion mutua

- **Contrato observable**: [contractual por spec] Resizer.fromConfig(parent) lee las secciones `resizer` y `optimal-size-exploring-resizer`: solo la primera habilitada -> DefaultResizer; solo la segunda -> OptimalSizeExploringResizer; ninguna -> None; ambas -> ResizerInitializationException("cannot enable both resizer and optimal-size-exploring-resizer").
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:80-116 ; actor/src/main/resources/reference.conf:239-347 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:61-102
- **Condiciones**: Claves: enabled, lower-bound, upper-bound, pressure-threshold, rampup-rate, backoff-threshold, backoff-rate, messages-per-resize (defaults reference.conf).
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-RT-004 ; AC-RT-014
- **Equivalente Rust propuesto**: `Resizer::from_config(&Config) -> Result<Option<Resizer>, ResizerInitError>` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: resizer.enabled=on -> DefaultResizer - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:67-75.
  - A2: optimal-size-exploring-resizer.enabled=on -> DefaultOptimalSizeExploringResizer - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:76-84.
  - A3: Ambas habilitadas -> ResizerInitializationException - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:85-98.
  - A4: Ninguna (defecto) -> None - actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:99-102.
  - A5: DefaultResizer.fromConfig(cfg) lee `resizer.enabled` y `cfg.getConfig("resizer")` - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:111-115; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell) con Config de strings.
- **Decisiones**: Q-RT-3, Q-X-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-014 - OptimalSizeExploringResizer

- **Contrato observable**: [contractual por spec] `DefaultOptimalSizeExploringResizer` (implementacion unica del trait `OptimalSizeExploringResizer extends Resizer`) decide periodicamente cuantos routees anadir o quitar a un pool, a partir de un log de rendimiento por tamano de pool (`performanceLog: Map[PoolSize, Duration]` = tiempo medio por mensaje procesado) y un registro del ultimo chequeo (`ResizeRecord`: racha de infrautilizacion, contador de mensajes, longitud total de colas, instante). Tres operaciones, una por invocacion: **reducir** si hubo infrautilizacion sostenida, **explorar** un tamano cercano al azar, u **optimizar** hacia el tamano adyacente con mejor rendimiento. Se activa por configuracion (`optimal-size-exploring-resizer.enabled = on`, AC-RT-013.3) o por codigo.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/OptimalSizeExploringResizer.scala:31-320 ; actor/src/main/scala/org/apache/pekko/routing/Resizer.scala:280-336 (`ResizablePoolCell`: `isTimeForResize`, `tryReportMessageCount`, `resize`) ; actor/src/main/resources/reference.conf:288-347 ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/MetricsBasedResizerSpec.scala:89-111,113-310,312-345,347-365,367-384 ; actor-tests/src/test/scala/org/apache/pekko/routing/ResizerSpec.scala:76-84
- **Precondiciones**: `lowerBound >= 0`, `upperBound >= 0`, `upperBound >= lowerBound`, `numOfAdjacentSizesToConsiderDuringOptimization >= 2`, `exploreStepSize >= 0`, `downsizeRatio >= 0`, `chanceOfScalingDownWhenFull`, `explorationProbability` y `weightOfLatestMetric` en [0, 1]. `actionInterval` y `downsizeAfterUnderutilizedFor` NO se validan (derivado del codigo, :179-196). `reportMessageCount` "no es thread safe" (doc :35): solo se invoca desde el actor del router.
- **Comportamiento**:
  - **Valores por defecto**: la case class usa lowerBound=1, upperBound=30, chanceOfScalingDownWhenFull=0.2, actionInterval=5s, numOfAdjacentSizes=16, exploreStepSize=0.1, downsizeRatio=0.8, downsizeAfterUnderutilizedFor=72h, explorationProbability=0.4, weightOfLatestMetric=0.5 (:129-139). `reference.conf` define las mismas claves con los mismos valores EXCEPTO `upper-bound = 10` (reference.conf:304) frente a 30 del constructor: el valor configurado manda cuando se crea desde `Resizer.fromConfig`. Mapeo de claves (:69-80): lower-bound, upper-bound, chance-of-ramping-down-when-full -> chanceOfScalingDownWhenFull, action-interval, downsize-after-underutilized-for, optimization-range -> numOfAdjacentSizesToConsiderDuringOptimization, explore-step-size, chance-of-exploration -> explorationProbability, weight-of-latest-metric, downsize-ratio.
  - **`isTimeForResize(messageCounter)`** = `System.nanoTime() > record.checkTime + actionInterval.toNanos` (el argumento se ignora); con `checkTime = 0` (sin historia) es verdadero.
  - **`reportMessageCount(routees, messageCounter)`** -> `updatedStats`: por routee `ActorRefRoutee` con celda `ActorCell`: carga = `mailbox.numberOfMessages + (currentMessage != null ? 1 : 0)`; para otras celdas `numberOfMessages`; para otros routees 0. `totalQueueLength` = suma; `utilized` = routees con carga > 0; `fullyUtilized` = `utilized == currentSize`. Racha de infrautilizacion: si `fullyUtilized` -> None; si no, `Some(UnderUtilizationStreak(start = inicio previo o ahora, highestUtilization = max(previo, utilized)))`. El log de rendimiento solo se actualiza si `fullyUtilized && no habia racha && record.checkTime > 0 && totalProcessed > 0`, con `totalProcessed = (queueAnterior - queueActual) + (messageCounter - messageCountAnterior)`, `last = (nanoTime - checkTime) / totalProcessed`, y `performanceLog(currentSize) = last` si es nuevo o `anterior*(1-w) + last*w` (w = weightOfLatestMetric). Siempre se guarda el nuevo `ResizeRecord(racha, messageCounter, totalQueueLength, nanoTime)`.
  - **`resize(routees)`** (tamano actual `n`): (1) si hay racha cuyo `start` es anterior a `ahora - downsizeAfterUnderutilizedFor`: `cambio = min((highestUtilization * downsizeRatio).toInt - n, 0)` (nunca crece); (2) si no, si `performanceLog` vacio o hay racha: 0; (3) si no, con probabilidad `explorationProbability` (y `!stopExploring`) **explore**, si no **optimize**. Resultado: `max(lowerBound, min(cambio + n, upperBound)) - n`. **explore(n)**: `cambio = max(1, random.nextInt(ceil(n * exploreStepSize)))`, negativo con probabilidad `chanceOfScalingDownWhenFull`. **optimize(n)**: considera los tamanos del log dentro de `numOfAdjacentSizes/2` tamanos a cada lado de `n` (izquierda: tamanos `< n`; derecha: `>= n`; ordenados por distancia; el limite es el mas lejano elegido, o `n` si no hay), elige el de menor duracion media (`minBy`), y devuelve `ceil(movimiento)` si `movimiento >= 0` y `floor(movimiento)` si `< 0`, con `movimiento = (optimo - n) / 2.0` (se acerca a la mitad del camino, redondeando alejando de 0).
  - **Integracion** con `ResizablePoolCell`: el router llama `reportMessageCount(router.routees, resizeCounter.get())` (solo si el resizer es `OptimalSizeExploringResizer`) justo antes de `resize` en cada Resize (inicial en `preSuperStart` y por mensaje de gestion cuando `isTimeForResize` y no hay resize en curso); `resizeCounter` solo cuenta mensajes que no son de gestion.
- **Errores**: `IllegalArgumentException` lanzada directamente (sin prefijo `requirement failed: `) en la construccion: "lowerBound must be >= 0.0, was: [x.0]" (los parametros enteros se formatean como `Double`: "was: [-1.0]"), "upperBound must be >= 0.0, was: [..]", "upperBound must be >= lowerBound, was: [<upper>] < [<lower>]" (enteros), "numOfAdjacentSizesToConsiderDuringOptimization must be >= 2.0, was: [..]", "exploreStepSize must be >= 0.0, was: [..]", "downsizeRatio must be >= 0.0, was: [..]", "<param> must be between 0 and 1 (inclusive), was: [..]" para las tres probabilidades (OptimalSizeExploringResizer.scala:168-196). Caso limite derivado y NO confirmado: `explore` con `n = 0` y `performanceLog` no vacio llamaria a `nextInt(0)` (IllegalArgumentException del JDK); no hay test.
- **Orden / concurrencia**: ejecucion serializada en el actor del router (Resize es un mensaje de gestion); `performanceLog` y `record` son `var` privadas del resizer, no atomicas. La decision usa reloj de pared (`LocalDateTime.now`) para la racha y reloj monotono (`System.nanoTime`) para `checkTime` y duraciones.
- **Dependencias**: AC-RT-013.2 ; AC-RT-013.3 ; AC-RT-003.1 ; AC-MBX-019 (vista del mailbox: `numberOfMessages`, `currentMessage`)
- **Equivalente Rust propuesto**: `struct OptimalSizeExploringResizer { params, performance_log: BTreeMap<usize, Duration>, record: ResizeRecord, stop_exploring: bool }` con un trait `RouteeLoad { fn pending_messages(&self) -> usize }` (mailbox + mensaje actual; Q-RT-4/AC-MBX-019), `Clock { monotonic_nanos(), wall_now() }` y `Rng { next_f64(), next_below(n) }` inyectables (el aleatorio de produccion es `rand::thread_rng`). `reset`/`resize` puros salvo estado interno. Viabilidad: alta para `resize`, `optimize`, `explore` (aritmetica pura) y `update_stats` (dado un snapshot de cargas); media para la integracion (exige la vista del mailbox). Paridad: con reloj y rng inyectados la aritmetica es identica; con rng real solo es comparable estadisticamente (la secuencia aleatoria no es reproducible entre Pekko y Rust). **Diferencias**: `BTreeMap` ordena por tamano (Pekko usa `Map` sin orden; el resultado de `minBy` en empate de duraciones depende del orden de iteracion del `Map` inmutable de Scala: el empate no esta afirmado por ningun test, Rust debe fijar un orden y documentarlo); `Duration` de Rust es sin signo y de precision ns como `scala.concurrent.duration.Duration`; `downsize-after-underutilized-for = 72h` requiere aritmetica de fechas (`SystemTime`) sin `LocalDateTime`.
- **Aserciones**:
  - A1: `isTimeForResize` es verdadero con historia vacia (`checkTime = 0`) - actor-tests/src/test/scala/org/apache/pekko/routing/MetricsBasedResizerSpec.scala:91-95 ; falso si el ultimo resize fue hace 8 s con `actionInterval = 10 s` - :97-102 ; verdadero si fue hace 11 s - :104-109.
  - A2: `reportMessageCount` registra `messageCount` (3) - :115-119 ; registra `totalQueueLength`: 0 con routees ociosos y 3 tras `sendToAll(await = true)` mas un mensaje extra (2 en proceso + 1 en mailbox) - :121-135.
  - A3: Con 2 routees ociosos se inicia una racha de infrautilizacion con `start` ~ahora (+-1 s) - :137-143 ; se detiene (None) cuando todos los routees estan ocupados - :145-162 ; si ya habia racha y sigue sin estar totalmente utilizado, el `start` no cambia - :164-172 ; `highestUtilization` no baja si la utilizacion actual es menor (se mantiene 2) - :174-186 y sube si es mayor (de 1 a 2) - :188-206.
  - A4: No se registra rendimiento cuando no estuvo totalmente utilizado en dos chequeos consecutivos - :208-219 ; ni cuando no se proceso ningun mensaje - :221-233.
  - A5: Se registra rendimiento con el tamano de pool correcto (`performanceLog.get(2)` definido) - :235-248 ; la velocidad registrada es ~ (tiempo transcurrido)/2 con tolerancia del 10 % (300 ms de pausa) - :250-275 ; la entrada previa se actualiza con peso 0.5: con 50 ms antiguos y nueva velocidad `v`, el resultado es ~ `(v + 50)/2` +- 10 % - :277-308.
  - A6: Reduccion por infrautilizacion: racha iniciada hace 73 h (`downsizeAfterUnderutilizedFor = 72 h`, `downsizeRatio = 0.5`, `highestUtilization = 8`) con 20 routees -> `resize == 4 - 20` - :313-320.
  - A7: Sin historia no reduce (`resize == 0` con 10 routees y valores por defecto) - :322-325 ; siempre sube a `lowerBound` (50 con 20 routees -> +30) - :327-330 ; siempre baja a `upperBound` (50 con 80 -> -30) - :332-335.
  - A8: Explorar con `explorationProbability = 1` y `exploreStepSize = 0.3` sobre 10 routees produce 100 muestras con `1 <= |cambio| <= 3` - :337-344.
  - A9: Optimizar (`explorationProbability = 0`) con log {7:5ms, 10:3ms, 11:2ms, 12:4ms}: `resize(10 routees) == 1`, `resize(12) == -1`, `resize(7) == 2` - :348-354 ; con `optimization-range = 4` y log {7:5, 8:2, 10:3, 11:4, 12:3, 13:1} ignora las muestras lejanas: `resize(10) == -1` (optimo 8, movimiento -1) - :356-364 (reconstruido a mano, coincide con la aritmetica de optimize).
  - A10: Un pool `RoundRobinPool(nrOfInstances = 0, resizer = Some(DefaultOptimalSizeExploringResizer(lowerBound = 2)))` arranca con `lowerBound` routees (`GetRoutees.size == 2`) - :372-382 ; `Resizer.fromConfig` con `optimal-size-exploring-resizer.enabled = on` devuelve un `DefaultOptimalSizeExploringResizer` - ResizerSpec.scala:76-84.
  - A11: Los mensajes exactos de validacion, los valores por defecto del constructor frente a `reference.conf` (upper-bound 30 vs 10) y el mapeo de claves de `OptimalSizeExploringResizer.apply(Config)` - *no afirmada por spec* (derivada del codigo :69-80,129-196 y reference.conf:291-346; ResizerSpec:76-84 solo comprueba el tipo). Caracterizacion propuesta: `from_config` con solo `enabled = on` -> upper_bound == 10 y resto == defaults del constructor; construir con lowerBound=-1 -> Err("lowerBound must be >= 0.0, was: [-1.0]").
- **Validacion prevista**: test portado de MetricsBasedResizerSpec (A1-A10) adaptado a rng/clock inyectados: A6, A7, A9 y la aritmetica de A8/A1 son deterministas y se validan con valores exactos; A2-A5 requieren routees reales (ocupados por latches) o un `RouteeLoad` de prueba; A5 con tolerancia del 10 % se transforma en un `Clock` simulado con igualdad exacta (la tolerancia del original es de timing real). Caracterizacion nueva para A11 (marcada como tal). Oraculo diferencial: no aplica para la parte aleatoria/temporal; para `resize`/`optimize` con log fijo seria posible via reflexion sobre miembros `private[routing]` (publicos en bytecode) pero no se exige.
- **Decisiones**: Q-RT-4 (vista de solo lectura del mailbox: bloquea la integracion `reportMessageCount` hasta que AC-MBX-019 la ofrezca; la logica pura `resize`/`optimize`/`explore` puede avanzar sin ella), Q-X-1 (HOCON: claves de `optimal-size-exploring-resizer`), Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-015 - Listeners / Listen / Deafen / WithListeners

- **Contrato observable**: [contractual por spec] Trait mixin: listeners en TreeSet[ActorRef] (ordenado por ActorRef), Listen(l) agrega, Deafen(l) quita, WithListeners(f) aplica f a cada listener, gossip(msg) envia a todos. listenerManagement es el Receive a componer.
- **Fuente**: actor/src/main/scala/org/apache/pekko/routing/Listeners.scala:22-62 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/routing/ListenerSpec.scala:29-70
- **Condiciones**: El TreeSet exige que ActorRef sea Comparable (orden por path/uid).
- **Orden / concurrencia / ciclo de vida**: gossip itera en el orden del TreeSet; sender implicito de gossip = noSender salvo que se pase.
- **Dependencias**: -
- **Equivalente Rust propuesto**: trait `Listeners { fn listeners(&mut self) -> &mut BTreeSet<ActorRef>; fn gossip(&self, msg) }` **Diferencias observables**: Requiere Ord en ActorRef; el orden debe ser estable (path + uid).
- **Aserciones**:
  - A1: Con 3 listeners, Deafen(a3), WithListeners(_ ! "foo") y gossip("bar"): barCount == 2 y fooLatch(2) se abre - actor-tests/src/test/scala/org/apache/pekko/actor/routing/ListenerSpec.scala:29-70.
  - A2: Listen duplicado es idempotente (TreeSet) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Listeners.scala:43-50; *no afirmada por spec*.
  - A3: WithListeners(f) y Listen/Deafen son sealed (ListenerMessage) - derivada del codigo actor/src/main/scala/org/apache/pekko/routing/Listeners.scala:27-33; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite crear routers y comparar los destinatarios elegidos de forma determinista (round robin, broadcast, consistent hashing con claves String/bytes); lo aleatorio/temporal solo estadisticamente.
- **Decisiones**: Q-RT-8
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-RT-016 - Configuracion de deployment de routers (router.type-mapping, nr-of-instances, within, virtual-nodes-factor, tail-chopping-router.interval, routees.paths, pool-dispatcher, resizer)

- **Contrato observable**: [contractual por spec] Deployer lee `pekko.actor.deployment.<path>` con fallback a `default`; `router` puede ser un nombre del mapping `pekko.actor.router.type-mapping` (13 pares nombre -> clase) o un FQCN de un CustomRouterConfig con constructor (Config[, DynamicAccess]); cada Pool/Group se construye con `fromConfig(config)` leyendo nr-of-instances, resizer, within, virtual-nodes-factor, interval, routees.paths.
- **Fuente**: actor/src/main/resources/reference.conf:147-163,169-233,239-347 ; actor/src/main/scala/org/apache/pekko/actor/Deployer.scala:233-290 ; actor/src/main/scala/org/apache/pekko/routing/RoundRobin.scala:92-100 ; actor/src/main/scala/org/apache/pekko/routing/ScatterGatherFirstCompleted.scala (within) ; actor/src/main/scala/org/apache/pekko/routing/TailChopping.scala (interval) ; tests: actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:139-211
- **Condiciones**: La config manda sobre el codigo para el mismo nombre (ver AC-RT-004).
- **Orden / concurrencia / ciclo de vida**: La resolucion del deployment ocurre al crear el actor (actorOf).
- **Dependencias**: AC-CFG-012 ; AC-CFG-014 ; AC-RT-013.3
- **Equivalente Rust propuesto**: registro de fabricas por nombre (`router.type-mapping`) y `fn from_config(&Config)` por router **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: type-mapping contiene: from-code, round-robin-pool/group, random-pool/group, balancing-pool, smallest-mailbox-pool, broadcast-pool/group, scatter-gather-pool/group, tail-chopping-pool/group, consistent-hashing-pool/group - actor/src/main/resources/reference.conf:148-164.
  - A2: Defaults: router="from-code", nr-of-instances=1, within=5 seconds, virtual-nodes-factor=10, tail-chopping-router.interval=10 milliseconds, routees.paths=[], resizer.enabled=off - actor/src/main/resources/reference.conf:204-220,239-255.
  - A3: Custom router por FQCN con config `foo = bar` responde "bar" - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:190-194.
  - A4: Router configurado para un hijo de un actor de sistema (`/sys-parent/round` con 6 routees) - actor-tests/src/test/scala/org/apache/pekko/routing/ConfiguredLocalRoutingSpec.scala:196-205.
  - A5: Deploy IO-DNS: "/IO-DNS/inet-address" usa consistent-hashing-pool con 4 instancias y mailbox unbounded - actor/src/main/resources/reference.conf:351-356 (fuera de alcance: IO).
- **Oraculo**: oraculo: viable (jshell) para el mapeo de tipos y valores por defecto.
- **Decisiones**: Q-RT-3, Q-X-2, Q-X-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-001.1 - Orden topologico de fases (DAG) y deteccion de ciclos

- **Contrato observable**: [contractual por spec] Las fases se ordenan con DFS: toda fase aparece despues de las que dependen-de; fases referenciadas en depends-on pero no definidas tambien cuentan; un ciclo (incluida autodependencia) lanza IllegalArgumentException "Cycle detected in graph of phases. It must be a DAG. phase [<u>] depends transitively on itself. All dependencies: <phases>".
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:333-363 ; actor/src/main/resources/reference.conf:1346-1451 ; docs/src/main/paradox/coordinated-shutdown.md (sin comparar) ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:38-66,72-122
- **Condiciones**: unmarked = claves + todas las dependencias; el orden entre fases independientes es arbitrario (depende del iterador del Set).
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CFG-001
- **Equivalente Rust propuesto**: `fn topological_sort(phases: &BTreeMap<String, Phase>) -> Result<Vec<String>, CycleError>` **Diferencias observables**: Orden entre ramas independientes no esta garantizado: los tests comparan solo restricciones; usar BTreeSet para determinismo.
- **Aserciones**:
  - A1: Map vacio -> Nil; {a} -> [a]; {b dep a} -> [a,b]; {c dep a, b dep a} -> a primero, luego b/c en cualquier orden - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:73-82.
  - A2: {b dep a, c dep b} -> [a,b,c]; {c dep (a,b), b dep a} -> [a,b,c]; {c dep (a,b)} -> c ultimo - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:84-91.
  - A3: {b->a, c->b, d->(b,c), e->d} -> [a,b,c,d,e]; dos cadenas independientes preservan su orden interno - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:93-101.
  - A4: Ciclos: a dep a; a<->b; c->(b), b->c; d->..->d -> IllegalArgumentException - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:104-120.
  - A5: Mensaje exacto del ciclo (sin prefijo `requirement failed:`, `throw` directo) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:345-349; *no afirmada por spec* (solo el tipo). El resultado es `result.reverse` del post-orden DFS (:363) y `unmarked.head` depende de la iteracion de un `Set` inmutable: el orden entre ramas independientes no esta fijado; `All dependencies: $phases` usa el `toString` de `Map[String, Phase]` de Scala ("Map(a -> Phase(Set(a),5 seconds,true,true), ...)"), formato que Rust no necesita replicar salvo decision (Q-CS-1).
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-001.2 - phasesFromConfig: lectura de fases (depends-on, timeout, recover, enabled, default-phase-timeout)

- **Contrato observable**: [contractual por spec] Cada entrada de `phases` debe ser un objeto; defaults por fase: timeout = default-phase-timeout, recover = true, enabled = true, depends-on = []; un valor que no es objeto lanza IllegalArgumentException "Expected object value for [<k>], got [<v>]".
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:298-331 ; actor/src/main/resources/reference.conf:1297-1452 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:502-521
- **Condiciones**: Las claves de fase son nombres; depends-on es lista de strings.
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CFG-001 ; AC-CS-001.1
- **Equivalente Rust propuesto**: `fn phases_from_config(&Config) -> Result<BTreeMap<String, Phase>>` **Diferencias observables**: Depende del parser HOCON (Q-X-1): duraciones y booleanos "on/off".
- **Aserciones**:
  - A1: Config con default-phase-timeout=10s, a={}, b{depends-on=[a],timeout=15s}, c{depends-on=[a,b],recover=off} produce Phase(Set.empty,10s,true,true), Phase({a},15s,true,true), Phase({a,b},10s,false,true) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:502-521.
  - A2: Valor que no es objeto -> IllegalArgumentException("Expected object value for [k], got [v]") - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:328-329; *no afirmada por spec*.
- **Oraculo**: no aplica: funcion interna; observable via orderedPhases.
- **Decisiones**: Q-CS-1, Q-X-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-002 - Fases predefinidas (incluye las de cluster, vacias en local) y constantes publicas

- **Contrato observable**: [contractual por spec] reference.conf define 12 fases encadenadas: before-service-unbind, service-unbind, service-requests-done, service-stop, before-cluster-shutdown, cluster-sharding-shutdown-region (timeout 10s), cluster-leave, cluster-exiting (10s), cluster-exiting-done, cluster-shutdown, before-actor-system-terminate, actor-system-terminate (10s); constantes Phase* publicas.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:43-108 ; actor/src/main/resources/reference.conf:1346-1451 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:124-140
- **Condiciones**: Las fases de cluster existen aunque no haya cluster (vacias).
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CS-001.1 ; AC-CS-001.2
- **Equivalente Rust propuesto**: constantes `PHASE_*: &str` y config por defecto embebida **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: orderedPhases por defecto == [before-service-unbind, service-unbind, service-requests-done, service-stop, before-cluster-shutdown, cluster-sharding-shutdown-region, cluster-leave, cluster-exiting, cluster-exiting-done, cluster-shutdown, before-actor-system-terminate, actor-system-terminate] - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:124-140.
  - A2: default-phase-timeout = 5 s; timeouts propios: cluster-sharding-shutdown-region 10 s, cluster-exiting 10 s, actor-system-terminate 10 s - actor/src/main/resources/reference.conf:1300,1405,1420,1447; *no afirmados por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-3
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-003.1 - addTask / addCancellableTask: validaciones y semantica de fase

- **Contrato observable**: [contractual por spec] addTask(phase, name)(task) y addCancellableTask exigen fase conocida (definida o referenciada) y nombre no vacio (IllegalArgumentException por require); anadir no reemplaza tareas previas; las tareas de una fase corren en paralelo sin orden; la siguiente fase no empieza hasta que todas terminan.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:550-630 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:142-169
- **Condiciones**: knownPhases = phases.keySet ++ dependsOn.
- **Orden / concurrencia / ciclo de vida**: Paralelas dentro de la fase (Future.sequence); entre fases en serie.
- **Dependencias**: AC-CS-001.1
- **Equivalente Rust propuesto**: `add_task(phase: &str, name: &str, task: impl FnOnce() -> BoxFuture<Done>) -> Result<Cancellable, CsError>` **Diferencias observables**: Los requires pasan a Result::Err con los mismos mensajes.
- **Aserciones**:
  - A1: Fases a, b(dep a), c(dep b,a): orden A, B, B, C; la tarea b2 (100 ms) termina antes que c - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:142-169.
  - A2: Fase desconocida: require "Unknown phase [<phase>], known phases [<knownPhases>]. All phases (along with their optional dependencies) must be defined in configuration" (addCancellableTask) / mismo texto con espacio (addTask) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:565-567,606-609; *no afirmada por spec*.
  - A3: Nombre vacio: require "Set a task name when adding tasks to the Coordinated Shutdown. Try to use unique, self-explanatory names." - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:568-571,610-613; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-1
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-003.2 - Cancelacion (Cancellable), registro duplicado, tareas anadidas durante el run y concurrencia

- **Contrato observable**: [contractual por spec] addCancellableTask devuelve un Cancellable (cancel(): true si estaba pendiente; isCancelled). La misma tarea registrada N veces corre N veces menos las canceladas (identidad por objeto, no por nombre/igualdad). Durante el run se pueden anadir tareas a fases posteriores; cancelar una tarea en curso no la interrumpe. Cancelacion concurrente segura.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:404-532,564-573 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:171-364,486-500
- **Condiciones**: cancel() devuelve false si ya estaba en ejecucion o cancelada.
- **Orden / concurrencia / ciclo de vida**: Estado por tarea con AtomicReference; registro por fase en ConcurrentHashMap con merge (descarta canceladas al fusionar).
- **Dependencias**: AC-CS-003.1
- **Equivalente Rust propuesto**: registro `Vec<Arc<TaskDef>>` por fase con estado atomico {Pending, Cancelled, Running(promise)} **Diferencias observables**: Identidad por tarea = Arc distinto; no usar igualdad estructural (ver comentario C:411-416).
- **Aserciones**:
  - A1: Tres tareas copy1..3: cancelar la 2 deja 2 mensajes distintos (copy1, copy3); isCancelled refleja el estado - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:171-204.
  - A2: La misma tarea "labor" registrada 3 veces: cancelar la 1 deja 2 ejecuciones del mismo mensaje - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:206-237.
  - A3: taskA cancela taskB y A agrega B: mensajes {"A adds B", "A cancels B"}; B no ejecuta su cancelacion - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:239-307.
  - A4: 20 registros de concurrentTaskA, 10 cancelados desde hilos distintos (cancel() == true cada uno): corren 20 mensajes (messageA y BMessage) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:309-364.
  - A5: Una tarea de la fase a puede anadir una tarea a la fase b y se ejecuta (A luego B) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:486-500.
  - A6: Tarea invocada dos veces simultaneas: warning "Task [{}] in phase [{}] was invoked multiple times and deduplicated." - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:454-456; *no afirmada por spec*.
  - A7: Registro tardio: tareas anadidas despues de iniciar el run pueden no ejecutarse (doc) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:555-562; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-004.1 - run(reason, fromPhase): una sola vez, fases en orden, futuro compartido, shutdownReason

- **Contrato observable**: [contractual por spec] run(reason) ejecuta las fases en orden topologico solo la primera vez (CAS sobre Option[Reason]); llamadas posteriores devuelven el mismo Future sin re-ejecutar; run(reason, Some(fase)) empieza en esa fase; shutdownReason() es None antes y Some(razon de la primera llamada) despues. Loguea info "Running CoordinatedShutdown with reason [<reason>]".
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:682-778 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:142-169,366-401
- **Condiciones**: fromPhase desconocida: orderedPhases.dropWhile(_ != p) deja vacio (no hay error) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:770-773.
- **Orden / concurrencia / ciclo de vida**: Ejecuta en system.dispatchers.internalDispatcher; cada fase es flatMap de la anterior.
- **Dependencias**: AC-CS-003.1; AC-EVT-013.3
- **Equivalente Rust propuesto**: `fn run(&self, reason: Reason, from_phase: Option<&str>) -> SharedFuture<Done>` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: run desde "b": se ejecutan B y C (no A); shutdownReason == Some(CustomReason) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:366-384.
  - A2: Solo corre una vez: antes de run shutdownReason == None; tras run(CustomReason) Some(CustomReason); una segunda run(UnknownReason) no re-ejecuta y la razon sigue siendo CustomReason - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:386-401.
  - A3: Fase sin tareas: debug "Performing phase [..] with [0] tasks" y continua - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:729-732; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-2, Q-X-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-004.2 - Timeout por fase y recover (continuar o abortar con TimeoutException)

- **Contrato observable**: [contractual por spec] Cada fase tiene un timeout; si vence con recover=on se loguea warning "Coordinated shutdown phase [<f>] timed out after <t>" y se continua; con recover=off el Future falla con TimeoutException("Coordinated shutdown phase [<f>] timed out after <t>") y las fases siguientes no corren. Una tarea fallida con recover=on loguea warning "Task [<n>] failed in phase [<f>]: <msg>" y cuenta como Done.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:422-463,715-778 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:403-463
- **Condiciones**: after() lanza IllegalStateException cuando el scheduler esta cerrado: se devuelve result.
- **Orden / concurrencia / ciclo de vida**: firstCompletedOf(result, timeoutFut).
- **Dependencias**: AC-CS-004.1 ; AC-SCH-001; AC-ASK-008
- **Equivalente Rust propuesto**: tokio::time::timeout por fase + politica `recover` **Diferencias observables**: La duracion se muestra como "100 milliseconds" (toString de Duration de Scala): el formato debe replicarse en el Display.
- **Aserciones**:
  - A1: recover=on: a1 falla ("boom") -> warning "Task [a1] failed in phase [a]: boom"; la fase a espera a a2 (100 ms); b (100 ms, nunca completa) -> warning "Coordinated shutdown phase [b] timed out after 100 milliseconds"; C se ejecuta - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:403-441.
  - A2: recover=off y timeout: Future falla con TimeoutException y C no se ejecuta - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:443-463.
  - A3: Una tarea que lanza al construir el Future: con recover warning "Task [..] in phase [..] threw an exception before its future could be constructed: <msg>" ; sin recover Future fallido - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:442-452; *no afirmada por spec*.
  - A5: Con recover=off una tarea cuyo Future falla (sin timeout) hace fallar `run` con ESA excepcion (no con TimeoutException) y las fases siguientes no corren (`phaseResult.flatMap(_ => loop(remaining))` no se encadena); una tarea ya `Running` invocada de nuevo no se vuelve a ejecutar (A6 de .3) - derivada de CoordinatedShutdown.scala:437-454,768-773; *no afirmada por spec* (el spec afirma la rama recover=on con tarea fallida y la rama timeout con recover=off). La excepcion del timeout usa el `toString` de `FiniteDuration` de Scala ("100 milliseconds").
  - A4: actor-system-terminate: si el timeout dispara demasiado pronto (por terminacion del sistema) se devuelve `result` sin fallar - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:744-760; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-2, Q-X-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-004.3 - Fases deshabilitadas (enabled = off)

- **Contrato observable**: [contractual por spec] Una fase con enabled=off salta todas sus tareas y loguea info "Phase [<f>] disabled through configuration, skipping [<n>] tasks." (solo si tiene tareas registradas); el run continua.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:723-727 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:465-484
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CS-004.1
- **Equivalente Rust propuesto**: campo `enabled` en Phase **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: fase b deshabilitada: B no se ejecuta, C si, el resultado es Done y el log incluye "Phase [b] disabled through configuration" - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:465-484.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-005 - Reasons y reason-overrides (exit-code, terminate-actor-system, exit-jvm)

- **Contrato observable**: [contractual por spec] Reason es un trait abierto con 7 razones predefinidas: UnknownReason, ActorSystemTerminateReason, JvmExitReason, ClusterDowningReason, ClusterJoinUnsuccessfulReason, IncompatibleConfigurationDetectedReason, ClusterLeavingReason. `reason-overrides."<getClass.getName>"` sobreescribe exit-code, exit-jvm y terminate-actor-system; por defecto ClusterDowning y ClusterJoinUnsuccessful usan exit-code = -1.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:110-186,204-212 ; actor/src/main/resources/reference.conf:1330-1344 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:523-534
- **Condiciones**: Solo exit-jvm, exit-code y terminate-actor-system pueden sobreescribirse (doc reference.conf:1278-1281).
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CS-004.1 ; AC-CFG-001
- **Equivalente Rust propuesto**: trait `Reason` con `fn config_key(&self) -> &str` (nombre estable como el de la clase JVM) **Diferencias observables**: El nombre de clase JVM no existe en Rust: se necesita un identificador estable por razon que coincida con la clave de config.
- **Aserciones**:
  - A1: exit-code por defecto == 0 - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:523-527.
  - A2: confWithOverrides(conf, Some(ClusterDowningReason)) -> exit-code == -1 - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:529-534.
  - A3: La clave es `reason-overrides."<reason.getClass.getName>"` (p. ej. "org.apache.pekko.actor.CoordinatedShutdown$ClusterDowningReason$") con fallback a conf - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:205-212 y actor/src/main/resources/reference.conf:1338-1343; *no afirmada por spec* en la clave literal.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-4
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-006.1 - Fase actor-system-terminate: terminate-actor-system, exit-jvm, exit-code

- **Contrato observable**: [contractual por spec] Al ejecutar la fase actor-system-terminate (tarea interna "terminate-system"): con terminate-actor-system=on llama a finalTerminate y completa al terminar el ActorSystem (y System.exit(exitCode) si exit-jvm=on y no es salida por hook); con exit-jvm sin terminate sale inmediatamente. Si exit-jvm y terminate-actor-system, un hilo "CoordinatedShutdown-exit" fuerza System.exit si el sistema no termina en el timeout de la fase.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:238-276 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:536-545
- **Condiciones**: terminate-actor-system=off + exit-jvm=on: System.exit inmediato sin terminar el sistema.
- **Orden / concurrencia / ciclo de vida**: Tarea en la fase final; no anadir fases dependientes de ella (dispatcher y scheduler ya cerrados).
- **Dependencias**: AC-CS-004.2 ; AC-SYS-004
- **Equivalente Rust propuesto**: tarea interna registrada en `CoordinatedShutdown::init`; `std::process::exit` configurable **Diferencias observables**: "exit-jvm" saldra el proceso con `std::process::exit` (no hay JVM); mantener la clave de config.
- **Aserciones**:
  - A1: CoordinatedShutdown(sys).run(CustomReason) termina el ActorSystem (whenTerminated completo) y la razon queda en CustomReason - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:536-545.
  - A2: Con exit-jvm=on: System.exit(exit-code) tras el termino del sistema salvo hook JVM (runningJvmHook) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:264-269; *no afirmada por spec* (no se prueba la salida del proceso).
  - A3: Hilo de respaldo "CoordinatedShutdown-exit": si Await.ready(whenTerminated, timeout) falla y no es hook -> System.exit(exitCode) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:248-262; *no afirmada por spec*.
- **Oraculo**: no aplica: termina el proceso/sistema; solo la parte de razon/futuro es comparable.
- **Decisiones**: Q-CS-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-006.2 - Integracion con ActorSystem.terminate/close y combinacion de config invalida

- **Contrato observable**: [contractual por spec] ActorSystem.terminate() ejecuta CoordinatedShutdown(run con ActorSystemTerminateReason) si run-by-actor-system-terminate=on (y no esta abortando), si no finalTerminate. close() = terminate + Await(whenTerminated, close-actor-system-timeout). run-by-actor-system-terminate=on con terminate-actor-system=off lanza ConfigurationException "pekko.coordinated-shutdown.run-by-actor-system-terminate=on and pekko.coordinated-shutdown.terminate-actor-system=off is not a supported configuration combination." al crear el sistema.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:473-481,1117-1143 ; actor/src/main/resources/reference.conf:1302-1309,1325-1328 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:547-583
- **Condiciones**: close() bloquea hasta el timeout configurado.
- **Orden / concurrencia / ciclo de vida**: terminate() devuelve whenTerminated inmediatamente tras iniciar CS.
- **Dependencias**: AC-SYS-004 ; AC-CS-006.1
- **Equivalente Rust propuesto**: Settings::validate + `ActorSystem::terminate`/`close` delegando en CoordinatedShutdown **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: sys.terminate() completa y la razon es ActorSystemTerminateReason - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:547-556.
  - A2: Con run-by-actor-system-terminate=off, terminate() no ejecuta CS (shutdownReason == None) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:558-571.
  - A3: terminate-actor-system=off (con run-by... por defecto on) lanza ConfigurationException al crear el sistema - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:573-583.
  - A4: Texto exacto de la excepcion y close-actor-system-timeout = 60 s por defecto - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:477-480,1139-1140 y actor/src/main/resources/reference.conf:1309; *no afirmada por spec*.
- **Oraculo**: oraculo: viable (jshell): comprobar shutdownReason y la excepcion de configuracion.
- **Decisiones**: Q-CS-5
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-007.1 - addJvmShutdownHook / addCancellableJvmShutdownHook (API de hooks de apagado del proceso)

- **Contrato observable**: [contractual por spec] addCancellableJvmShutdownHook registra un hilo en el runtime (si no se inicio el run); devuelve un Cancellable que lo quita; contador (latch) de hooks; si ya hay run o el runtime esta apagando devuelve un Cancellable ya cancelado y loguea warning "Could not addJvmShutdownHook, due to: ..." en el segundo caso.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:367-383,536-548,815-898 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:585-663,761-807
- **Condiciones**: Nombre del hilo: "<system>-shutdown-hook-<n>" - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:840; *no afirmada por spec*.
- **Orden / concurrencia / ciclo de vida**: Los hooks corren concurrentemente en cualquier orden antes de los hooks internos de Pekko (Artery).
- **Dependencias**: AC-CS-007.2
- **Equivalente Rust propuesto**: trait `ProcessShutdownHooks { add_hook, remove_hook }` + `add_cancellable_process_shutdown_hook` **Diferencias observables**: En Rust: `std::panic`/`ctrlc`/`tokio::signal` o atexit; no hay `Runtime.addShutdownHook` equivalente directo (Q-CS-6).
- **Aserciones**:
  - A1: run-by-jvm-shutdown-hook=off, terminate-actor-system=off: tras agregar un hook de usuario hay 1 hook (sin hook del sistema); tras cancelar y apagar el sistema quedan 0 - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:585-600,761-807.
  - A2: run-by-jvm-shutdown-hook=on, terminate-actor-system=off: 2 hooks (usuario + sistema) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:602-618.
  - A3: on/on: 2 hooks (usuario + actor system) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:620-633.
  - A4: pekko.jvm-shutdown-hooks=off: solo el hook de usuario (1) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:635-649.
  - A5: CoordinatedShutdown(system) accesible tras terminar el sistema (no lanza) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:651-663.
  - A6: Validaciones del runtime mock (JDK): hook ya vivo -> IllegalArgumentException("Hook already running"); ya registrado -> "Hook previously registered"; apagando -> IllegalStateException("Shutdown in progress") - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:770-795 (mock del test; comportamiento del JDK, no de Pekko).
- **Oraculo**: no aplica: depende del runtime del proceso (JVM).
- **Decisiones**: Q-CS-6
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-007.2 - Ejecucion de CoordinatedShutdown desde el hook de proceso (run-by-jvm-shutdown-hook)

- **Contrato observable**: [contractual por spec] Con pekko.jvm-shutdown-hooks y run-by-jvm-shutdown-hook en on, init registra un hook que marca runningJvmHook, y si el sistema no termino ejecuta run(JvmExitReason) esperando max(totalTimeout, 3 s); errores -> warning "CoordinatedShutdown from JVM shutdown failed: <msg>"; el hook se cancela al terminar el sistema para no filtrar referencias.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:214-236,278-296 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:602-663
- **Condiciones**: El hook no corre si whenTerminated ya esta completo.
- **Orden / concurrencia / ciclo de vida**: runningJvmHook evita System.exit desde la fase actor-system-terminate.
- **Dependencias**: AC-CS-007.1 ; AC-CS-005
- **Equivalente Rust propuesto**: registro del hook de senal (SIGTERM/SIGINT) opcional **Diferencias observables**: SIGINT no funciona con hooks JVM (doc reference.conf:1268-1269); en Rust se puede soportar SIGINT: diferencia a decidir.
- **Aserciones**:
  - A1: Con run-by-jvm-shutdown-hook=on existe 1 hook del sistema - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:602-618 (cuenta).
  - A2: Al terminar el sistema, el hook del actor system se cancela (shutdownHooks quedan 0) - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:803-804.
  - A3: run(JvmExitReason) esperado con Await.ready(.., max(totalTimeout, 3 s)) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:286-288; *no afirmada por spec*.
- **Oraculo**: no aplica: depende de senales del proceso.
- **Decisiones**: Q-CS-6
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-008 - addActorTerminationTask (mensaje de stop opcional, espera Terminated) y CoordinatedShutdownTerminationWatcher

- **Contrato observable**: [contractual por spec] La tarea envia stopMsg (si hay) al actor, lo vigila a traves de un actor del sistema (coordinatedShutdownTerminationWatcher) y completa Done al llegar su Terminated; actor ya terminado o ya visto -> completa; vigilar el mismo actor dos veces (misma o distinta fase) funciona; si no termina antes del deadline de la fase la promesa falla con TimeoutException "Actor [<a>] termination timed out after [<t>] during coordinated shutdown".
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:648-657,902-958 ; tests: actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:696-757
- **Condiciones**: No se puede usar ask (no se pueden crear actores durante el shutdown): se usa un actor de sistema con timers.
- **Orden / concurrencia / ciclo de vida**: Watch del actor solo la primera vez; el timer por promesa se cancela al completar.
- **Dependencias**: AC-CS-003.1 ; AC-DW-001
- **Equivalente Rust propuesto**: `add_actor_termination_task(phase, name, actor, stop: Option<Msg>)` + watcher interno **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: Con stop "stop": el actor recibe "stop"; el resultado no esta listo en 100 ms; tras PoisonPill completa Done - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:696-706.
  - A2: Sin mensaje de stop: no se envia nada; completa tras PoisonPill - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:708-718.
  - A3: Actor ya terminado antes: completa Done - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:720-730.
  - A4: Mismo actor en la misma fase con stop1/stop2: recibe ambos y completa tras PoisonPill - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:732-742.
  - A5: Mismo actor en dos fases: recibe solo el stop de la primera (stopa) y completa; la segunda ve alreadySeenTerminated - actor-tests/src/test/scala/org/apache/pekko/actor/CoordinatedShutdownSpec.scala:744-757 ; codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:923,950.
  - A6: Texto de timeout del watcher - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:952-955; *no afirmada por spec*.
- **Oraculo**: oraculo: pekko-actor 1.7.1 oficial via jshell permite ejecutar CoordinatedShutdown.run con tareas de prueba y comparar orden de fases/resultado; `topologicalSort`/`phasesFromConfig` son private[pekko] (no comparables directamente, solo via orderedPhases/run).
- **Decisiones**: Q-CS-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## AC-CS-009 - timeout(phase), totalTimeout, default-phase-timeout, close-actor-system-timeout

- **Contrato observable**: [contractual por spec] timeout(phase) devuelve el timeout configurado o lanza IllegalArgumentException "Unknown phase [<phase>]. All phases must be defined in configuration"; totalTimeout() es la suma de timeouts de las fases que tienen alguna tarea registrada; default-phase-timeout = 5 s.
- **Fuente**: actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:790-807 ; actor/src/main/resources/reference.conf:1298-1309 ; tests: - (sin spec dedicado; usado en CoordinatedShutdownSpec:287-289 indirectamente)
- **Condiciones**: n/a
- **Orden / concurrencia / ciclo de vida**: n/a
- **Dependencias**: AC-CS-001.2
- **Equivalente Rust propuesto**: `fn timeout(&self, phase) -> Result<Duration>` y `fn total_timeout(&self) -> Duration` **Diferencias observables**: ninguna prevista.
- **Aserciones**:
  - A1: timeout(phase desconocida) lanza IllegalArgumentException con el texto indicado - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:795-800; *no afirmada por spec*.
  - A2: totalTimeout() == suma de timeout(fase) para fases con tareas; sin tareas es 0 (el hook JVM usa max(.., 3 s)) - derivada del codigo actor/src/main/scala/org/apache/pekko/actor/CoordinatedShutdown.scala:514-520,805-807,286-287; *no afirmada por spec*.
  - A3: Defaults: default-phase-timeout = 5 s, close-actor-system-timeout = 60 s - actor/src/main/resources/reference.conf:1300,1309; *no afirmados por spec*.
- **Oraculo**: oraculo: viable (jshell): `CoordinatedShutdown.timeout(phase)` y `totalTimeout()` son publicas.
- **Decisiones**: Q-CS-2
- **Estado**: analysis=extracted, impl=pending, validation=pending

## Descomposiciones

- AC-ASK-001 -> AC-ASK-001.1 (ask feliz), .2 (entradas invalidas/terminados), .3 (AskTimeoutException).
- AC-ASK-009 -> AC-ASK-009.1 (intentos), .2 (demoras y backoff), .3 (predicado).
- AC-ASK-011 -> AC-ASK-011.1 (maquina de estados), .2 (callTimeout), .3 (backoff exponencial/constructor), .4 (callbacks/succeed/fail/sync).
- AC-ASK-015 -> AC-ASK-015.1 (props/validaciones/mensajes), .2 (onStop), .3 (onFailure), .4 (mientras detenido + reset), .5 (finalStopMessage), .6 (composicion de la estrategia de supervision; hijo nuevo del cierre 2026-10-31, aislado porque cruza .2 y .3 y concentra Q-ASK-7).
- AC-ASK-011 -> ... .5 (API Java CompletionStage y regresion de concurrencia #17415; hijo nuevo del cierre 2026-10-31).
- AC-FSM-001 -> AC-FSM-001.1 (DSL de State), .2 (when/initialize/despacho).
- AC-FSM-006 -> AC-FSM-006.1 (stop/onTermination/estado inexistente), .2 (terminacion externa).
- AC-RT-003 -> AC-RT-003.1 (ruteo en hilo del emisor/start), .2 (mensajes de gestion), .3 (evicion/parada).
- AC-RT-009 -> AC-RT-009.1 (seleccion por clave), .2 (ConsistentHash), .3 (MurmurHash).
- AC-RT-013 -> AC-RT-013.1 (capacidad), .2 (pressure/resize), .3 (fromConfig/exclusion mutua).
- AC-CS-001 -> AC-CS-001.1 (toposort), .2 (phasesFromConfig).
- AC-CS-003 -> AC-CS-003.1 (addTask), .2 (cancelacion/duplicados/concurrencia).
- AC-CS-004 -> AC-CS-004.1 (una sola vez/orden), .2 (timeout/recover), .3 (fases deshabilitadas).
- AC-CS-006 -> AC-CS-006.1 (fase final), .2 (integracion ActorSystem/config invalida).
- AC-CS-007 -> AC-CS-007.1 (API de hooks), .2 (run desde el hook).

## Omisiones agregadas

- AC-FSM-009: accesores stateName/stateData/nextStateData e initialize con IllegalStateException (FSM.scala:719-744; FSMTransitionSpec.scala:156-179).
- AC-RT-016: mapeo de configuracion de deployment de routers (reference.conf:154-170, 176-346; Deployer.scala:233-290; ConfiguredLocalRoutingSpec.scala:139-211).
- AC-RT-009.2 / AC-RT-009.3 (ConsistentHash y MurmurHash como filas propias; antes agrupadas en AC-RT-009 y sin aserciones).
- Archivos medidos sin cita por el orquestador en mi area: `actor-tests/.../pattern/CircuitBreakerStressSpec.scala` y `actor-tests/src/test/java/.../pattern/CircuitBreakerTest.java` (leidos en el cierre 2026-10-31 e incorporados como AC-ASK-011.5); `CircuitBreakerMTSpec.scala` si se leyo y se incorporo a AC-ASK-011.1.

## Contradicciones halladas y corregidas (inventario viejo vs. codigo/tests)

- AC-ASK-001 decia "ref no soportado -> Future fallido"; el codigo/test fija IllegalArgumentException con mensaje exacto (AskSpec:61-70) y para ref terminada AskTimeoutException tras re-enviar el mensaje (AskSupport:372-376).
- AC-ASK-010 decia "timeout negativo -> IllegalArgumentException"; el codigo exige length > 0 (tambien 0 falla) con texto "must not be negative" (PromiseRef.scala:166-172): Q-ASK-2.
- AC-ASK-011 decia "HalfOpen deja pasar una llamada que cierra o reabre"; el spec ademas fija CircuitBreakerOpenException para las demas llamadas y onCallBreakerOpen (CircuitBreakerSpec:299-309). Falta en el inventario: callTimeout=Zero ignora defineFailureFn (CircuitBreaker.scala:863-875): Q-ASK-4.
- AC-FSM-003 decia "cancelado por cualquier mensaje"; el codigo re-arma el timeout en cada makeTransition (incluido stay) con el valor del estado (FSM.scala:896-907).
- AC-FSM-006 decia "Failure se loguea en error" sin precisar: Throwable -> error con causa; otro -> error(msg.toString) (FSM.scala:947-951); y "Next state X does not exist" termina sin detener el actor (FSM.scala:882-884): Q-FSM-4.
- AC-FSM-007 decia "getLog devuelve los ultimos logDepth"; el codigo lo declara `protected` y guarda datos previos al evento (FSM.scala:1011-1019).
- AC-RT-001 decia "sin routees -> deadLetters": el codigo lo hace solo si el sender es InternalActorRef (Router.scala:135).
- AC-RT-003 decia "PoisonPill al router lo detiene (y a sus routees)": PoisonPill es AutoReceivedMessage (mensaje de gestion), no hay test que lo afirme en RoutingSpec; la parada del router al quedar sin routees si (RoutingSpec:68-88).
- AC-RT-010 decia "sin routees responde de inmediato con fallo": el tipo es TimeoutException("Timeout due to no routees") frente al Scaladoc que menciona AskTimeoutException: Q-RT-6.
- AC-RT-012: los tests de reparto de BalancingSpec estan `pending` upstream (BalancingSpec.scala:133-165); el inventario no lo indicaba.
- AC-CS-006 decia "terminate-actor-system=off con run-by-actor-system-terminate=on es invalido": el tipo exacto es ConfigurationException con texto fijo (ActorSystem.scala:478-481).

## Filas que siguen listed

- Ninguna fila de este grupo queda `listed` tras el cierre documental 2026-10-31: AC-ASK-015.1, AC-ASK-016, AC-ASK-017 y AC-RT-014 pasan a `extracted` con la implementacion y los cuerpos de los tests leidos (BackoffSupervisorSpec completo, BackoffOnRestartSupervisorSpec completo, Backoff.scala completo, Patterns.scala y PatternsTest.java completos, OptimalSizeExploringResizer.scala y MetricsBasedResizerSpec completos). Lo que sigue abierto no es de analisis sino de decision: Q-ASK-7/8/9, Q-RT-4 y Q-FSM-4 (ver `classic-patterns.decisions.tsv`) condicionan `impl`, no `analysis`.

## No revisado

- Documentacion publica `docs/src/main/paradox/{fsm,routing,coordinated-shutdown,actors}.md` no se comparo linea a linea con codigo/tests (solo se cita su existencia). Los ejemplos `docs/src/test/**` (BackoffSupervisorDocSpec/DocTest) solo se comprobaron con grep (todos usan `BackoffOpts`).
- StashJavaAPITestActors.java (Stash no es de este grupo), AbstractFSM.scala (cubierto por AC-JAPI-003).
- `pattern/package.scala` y `AbstractCircuitBreaker.java`/`AbstractPromiseActorRef.java` (solo offsets Unsafe): sin comportamiento observable propio (ver clasificacion abajo).
- Auditoria 2026-10-31: los bloques ASK-001..014, RT-005..013 y CS-* se contrastaron contra el codigo con muestreo dirigido (todas las afirmaciones marcadas *derivada*/*no afirmada* de FSM, CS, routing/Router, RoutedActorCell, SmallestMailbox, ConsistentHashing y Backoff*; y el cuerpo de los tests citados de FSMActorSpec, FSMTimingSpec, BackoffSupervisorSpec, BackoffOnRestartSupervisorSpec, SmallestMailboxSpec, MetricsBasedResizerSpec, PatternsTest, CircuitBreakerTest/StressSpec, CoordinatedShutdownSpec:584-803); el resto de las citas de linea de tests ASK-001..014 y RT-005..013 solo se verificaron mecanicamente (rango existente), no re-leyendo cada cuerpo.

## Cobertura

| Archivo de Pekko | Filas |
|---|---|
| actor/src/main/scala/org/apache/pekko/pattern/AskSupport.scala | AC-ASK-001.1-.3, AC-ASK-002, AC-ASK-003, AC-ASK-004 |
| .../pattern/extended/package.scala | AC-ASK-004 |
| .../pattern/StatusReply.scala | AC-ASK-005 |
| .../pattern/PipeToSupport.scala | AC-ASK-006 |
| .../pattern/GracefulStopSupport.scala | AC-ASK-007 |
| .../pattern/FutureTimeoutSupport.scala | AC-ASK-008 (+ AC-ASK-017 para la variante CompletionStage) |
| .../pattern/RetrySupport.scala | AC-ASK-009.1-.3 |
| .../pattern/PromiseRef.scala | AC-ASK-010 |
| .../pattern/CircuitBreaker.scala | AC-ASK-011.1-.5, AC-ASK-012 |
| .../pattern/CircuitBreakersRegistry.scala | AC-ASK-013 |
| .../pattern/internal/CircuitBreakerTelemetry.scala | AC-ASK-014 |
| .../pattern/BackoffSupervisor.scala, BackoffOptions.scala, HandleBackoff.scala | AC-ASK-015.1-.6 |
| .../pattern/internal/BackoffOnStopSupervisor.scala | AC-ASK-015.2, .4, .5, .6 |
| .../pattern/internal/BackoffOnRestartSupervisor.scala | AC-ASK-015.3, .4, .6 |
| .../pattern/Backoff.scala | AC-ASK-016 |
| .../pattern/Patterns.scala | AC-ASK-017 |
| .../pattern/package.scala | sin comportamiento propio (solo agrupa traits ask/pipe/... y alias de tipos); ver clasificacion |
| actor/src/main/java/.../pattern/AbstractCircuitBreaker.java, AbstractPromiseActorRef.java | sin comportamiento observable (offsets Unsafe de CAS); cubierto por AC-ASK-011/002 |
| .../actor/FSM.scala | AC-FSM-001.1-.2, 002, 003, 004, 005, 006.1-.2, 007, 008, 009 |
| .../routing/Router.scala | AC-RT-001 |
| .../routing/RouterConfig.scala | AC-RT-002, AC-RT-004, AC-RT-003.2 |
| .../routing/RoutedActorCell.scala, RoutedActorRef.scala | AC-RT-003.1-.3 |
| .../routing/RoundRobin.scala / Random.scala / Broadcast.scala | AC-RT-005 / 006 / 007 |
| .../routing/SmallestMailbox.scala | AC-RT-008 |
| .../routing/ConsistentHashing.scala, ConsistentHash.scala, MurmurHash.scala | AC-RT-009.1 / .2 / .3 |
| .../routing/ScatterGatherFirstCompleted.scala / TailChopping.scala / Balancing.scala | AC-RT-010 / 011 / 012 |
| .../routing/Resizer.scala | AC-RT-013.1-.3 |
| .../routing/OptimalSizeExploringResizer.scala | AC-RT-014 |
| .../routing/Listeners.scala | AC-RT-015 |
| .../actor/CoordinatedShutdown.scala | AC-CS-001.1 a AC-CS-009 |
| actor/src/main/resources/reference.conf (router/deployment, coordinated-shutdown, circuit-breaker, debug.fsm) | AC-RT-016, AC-RT-013.3, AC-RT-014, AC-CS-*, AC-ASK-011.3/013, AC-FSM-007 |

## Revisión de exhaustividad (cierre documental 2026-10-31)

Criterio: se contrastaron los arboles `actor/src/main/scala/org/apache/pekko/{pattern,routing}` (+ `pattern/internal`, `pattern/extended`), `actor/src/main/java/org/apache/pekko/pattern`, `actor/FSM.scala`, `actor/CoordinatedShutdown.scala`, las claves `pekko.coordinated-shutdown.*`, `pekko.circuit-breaker.*`, `pekko.actor.deployment.default.*`, `pekko.actor.router.type-mapping` y `pekko.actor.debug.fsm` de `reference.conf`, y los tests de `actor-tests` bajo `pattern/`, `routing/`, `actor/FSM*Spec`, `actor/CoordinatedShutdownSpec` y `actor/routing/ListenerSpec`. Clasificacion: C = cubierto por contratos concretos; D = duplicado o fachada equivalente; I = detalle interno sin contrato independiente (justificado); F = fuera de estos modulos con frontera explicita; P = pendiente de analisis (nunca se convierte en fuera de alcance).

| Elemento | Clase | Fila / justificacion |
|---|---|---|
| `AskSupport.scala` (`ask`, `?`, `AskableActorRef`, `AskableActorSelection`, `PromiseActorRef`, `AskTimeoutException`) | C | AC-ASK-001.1-.3, 002, 003, 004 |
| `extended/package.scala` (ask con `replyTo`) y `ExplicitAskSpec` | C | AC-ASK-004 |
| `StatusReply.scala`, `StatusReplySpec`, `StatusReplyTest.java` | C | AC-ASK-005 (A8 anade el test Java, antes sin cita) |
| `PipeToSupport.scala`, `PipeToSpec` | C | AC-ASK-006 |
| `GracefulStopSupport.scala` | C | AC-ASK-007 |
| `FutureTimeoutSupport.scala` | C | AC-ASK-008; formato ISO-8601 de la variante CompletionStage en AC-ASK-017 |
| `RetrySupport.scala` (`retry`, `calculateDelay`) | C | AC-ASK-009.1-.3 |
| `PromiseRef.scala` (`PromiseRef`, `FutureRef`, `AskPromiseRef`) | C | AC-ASK-010 |
| `CircuitBreaker.scala` y specs (`CircuitBreakerSpec`, `CircuitBreakerMTSpec`) | C | AC-ASK-011.1-.4, 012 |
| `CircuitBreakerStressSpec.scala`, `CircuitBreakerTest.java` (antes sin leer) | C | AC-ASK-011.5 (fila nueva) |
| `CircuitBreakersRegistry.scala`, `internal/CircuitBreakerTelemetry.scala` | C | AC-ASK-013, 014 |
| `BackoffSupervisor.scala`, `BackoffOptions.scala`, `HandleBackoff.scala`, `internal/BackoffOn*Supervisor.scala` | C | AC-ASK-015.1-.6 (.6 nueva: composicion de strategy) |
| `RetrySupport.calculateDelay` usado por backoff (`BackoffSupervisorSpec:272-290`) | C | AC-ASK-009.2 A3 |
| `Backoff.scala` (API deprecada) | D | AC-ASK-016: duplicado funcional de `BackoffOpts` con 5 diferencias de superficie enumeradas; sigue en alcance hasta Q-ASK-8 |
| `Patterns.scala` (`Patterns`, `PatternsCS`) + `PatternsTest.java` | D | AC-ASK-017: fachada Java con las diferencias derivadas enumeradas; sigue en alcance hasta Q-ASK-9 |
| `pattern/package.scala` (traits `AskSupport with PipeToSupport with FutureTimeoutSupport with GracefulStopSupport with RetrySupport` y alias) | I | Sin comportamiento propio: solo mezcla traits ya cubiertos por AC-ASK-001..009 |
| `AbstractCircuitBreaker.java`, `AbstractPromiseActorRef.java` | I | Solo `Unsafe.objectFieldOffset` para CAS; el equivalente Rust son atomicos (ver AC-ASK-011.1/002) |
| Claves `pekko.circuit-breaker.*` (`default`, `max-failures`, `call-timeout`, `reset-timeout`, `exponential-backoff`, `random-factor`, `max-reset-timeout`, `exception-allowlist`) | C | AC-ASK-011.3, 012, 013 |
| Clave `pekko.circuit-breaker.telemetry.implementations` (ausente de reference.conf) | C | AC-ASK-014 (Q-ASK-6) |
| `FSM.scala` (`FSM`, `LoggingFSM`, `State`, `Event`, `StopEvent`, `Reason`, `Timer`, `LogEntry`, `->`, `total2pf`) | C | AC-FSM-001.1-.2, 002-009 |
| `AbstractFSM`, `AbstractLoggingFSM`, `AbstractFSMWithStash` (Java) | D | Fachada de FSM.scala: AC-JAPI-003 (otro grupo) delega en las filas AC-FSM-*; sin comportamiento propio de timers/transiciones |
| `TestFSMRef` (acceso a estado/timers desde tests) | F | Capacidad de testkit: AC-TK-007; frontera = FSM expone `stateName`, `stateData`, `isTimerActive` y `isStateTimerActive` (privado de testing, FSMActorSpec:247-250) |
| `FSM` con `Stash` (`AbstractFSMWithStash`) | F | Stash es de otro grupo; la mezcla FSM + Stash no aporta contrato FSM nuevo |
| `Listeners.scala` (`Listen`, `Deafen`, `WithListeners`, `gossip`) | C | AC-RT-015 y AC-FSM-002 A9/A10 |
| `Router.scala` (`Router`, `Routee`, `Broadcast`, `RouterEnvelope`) | C | AC-RT-001 (A7/A8 nuevos) |
| `RouterConfig.scala` (`RouterConfig`, `Pool`, `Group`, `CustomRouterConfig`, `FromConfig`, `NoRouter`, mensajes de gestion) | C | AC-RT-002, 003.2, 004 |
| `RoutedActorCell.scala`, `RoutedActorRef.scala` | C | AC-RT-003.1-.3 |
| `RoundRobin`, `Random`, `Broadcast`, `SmallestMailbox` | C | AC-RT-005..008 |
| `ConsistentHashing.scala`, `ConsistentHash.scala`, `MurmurHash.scala` | C | AC-RT-009.1-.3 |
| `ScatterGatherFirstCompleted`, `TailChopping`, `Balancing` | C | AC-RT-010..012 |
| `Resizer.scala` (`Resizer`, `DefaultResizer`, `ResizablePoolCell`, `ResizablePoolActor`, `Resizer.fromConfig`) | C | AC-RT-013.1-.3 |
| `OptimalSizeExploringResizer.scala` y `MetricsBasedResizerSpec` | C | AC-RT-014 (antes listed) |
| Configuracion de deployment de routers (`router.type-mapping`, `nr-of-instances`, `within`, `virtual-nodes-factor`, `tail-chopping-router.interval`, `routees.paths`, `pool-dispatcher`, `resizer`, `optimal-size-exploring-resizer`) | C | AC-RT-016, 013.3, 014 |
| Router `/IO-DNS/inet-address` (consistent-hashing-pool de IO) | F | Frontera: modulo IO (otro grupo); aqui solo se documenta como ejemplo de despliegue (AC-RT-016 A5) |
| `Deployer` (lookup/merge de deployments) | F | Frontera: AC-CFG-012/014 (config); este grupo solo consume `lookup` y la precedencia (AC-RT-004) |
| `RouterActor.routingLogicController` (AdaptiveLoadBalancing de cluster) | F | Frontera: cluster fuera de estos modulos; el gancho (`routingLogicController` por defecto `None`) esta en AC-RT-003.2 A6 |
| `CoordinatedShutdown.scala` (fases, tareas, run, hooks, razones, watcher) | C | AC-CS-001.1 a 009 |
| Claves `pekko.coordinated-shutdown.*` (`default-phase-timeout`, `terminate-actor-system`, `close-actor-system-timeout`, `exit-jvm`, `exit-code`, `run-by-jvm-shutdown-hook`, `run-by-actor-system-terminate`, `reason-overrides`, `phases.*`) y `pekko.jvm-shutdown-hooks` | C | AC-CS-001.2, 002, 005, 006.1-.2, 007.1-.2, 009 |
| Fases de cluster predefinidas (`cluster-*`, `before-cluster-shutdown`) | C | AC-CS-002 (se mantienen vacias en local, Q-CS-3) |
| `ActorSystem.terminate/close/registerOnTermination` y `finalTerminate` | F | Frontera: AC-SYS-004 (este grupo solo especifica la integracion con CoordinatedShutdown en AC-CS-006.2) |
| `Cancellable.alreadyCancelled` y `Deadline`/`Timers` usados por el watcher | I | Utilidades internas: contrato observable ya incluido en AC-CS-007.1 A (Cancellable ya cancelado) y AC-CS-008 |
| Tests de rendimiento o hilos virtuales de routing (`ForkJoinPool*Spec`, `ActorCreationPerfSpec`) | F | Frontera: AC-DSP / sin contrato (README "Cobertura"); no tocan pattern/routing |
| Diferencias Java/Scala restantes (`getInstance`, `getRoutees`, `Optional`, `Runnable`, `Supplier`) | I | Sobrecargas Java sin semantica propia; las sobrecargas con semantica observable estan en AC-ASK-017 y AC-CS-007.1 |
| Integracion Classic/Typed de ask, backoff y breakers (`ActorContext.ask`, `Behaviors.supervise(...).onFailure(SupervisorStrategy.restartWithBackoff)`, `BackoffSupervisor` en typed) | F | Frontera: Typed vive en AT-*; el contrato Classic de `BackoffSupervisor` (AC-ASK-015.*) es la referencia para el equivalente Typed (la referencia Typed vive en actor-typed/src/main/scala/org/apache/pekko/actor/typed/SupervisorStrategy.scala, que menciona BackoffSupervisor; su contrato pertenece a los grupos Typed) |
| Pendiente de analisis (P) | - | Ninguno en este grupo |

Omisiones reales detectadas y filas nuevas: AC-ASK-015.6 (composicion de strategy del supervisor de backoff; antes repartida entre 015.2/015.3 sin aserciones propias) y AC-ASK-011.5 (CircuitBreakerStressSpec y CircuitBreakerTest.java, medidos pero no leidos en el cierre anterior). Contradicciones corregidas en la auditoria: AC-ASK-015.2 (decider por defecto "Stop en onStop" era falso: Restart inmediato sin backoff; citas de A1), AC-RT-003.3 (retirada la afirmacion de PoisonPill no respaldada por spec), AC-RT-008 (formula del score y trato de routees no locales), AC-ASK-005 (StatusReplyTest.java si afirma parte de A6), AC-FSM-006.1 A4 (consecuencias exactas del estado inexistente), AC-FSM-001.1 A7 (la igualdad de State ignora `notifies`).
