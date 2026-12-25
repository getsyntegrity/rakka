# Paquete de decisiones para el Owner — lote 02 (Ola 0)

Nada de esto está aceptado: cada recomendación sigue `proposed` en `docs/decisions/register.tsv` hasta que el Owner responda.
Cuando responda se registra en `docs/decisions/owner-decisions.tsv`, se regenera el paquete y recién entonces se cierran las filas afectadas (hoy quedan `partial`).

### P06 UTIL-PLATAFORMA

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-UTIL-18 — Zona horaria del sistema para Helpers.timestamp | (a) dependencia con base de zonas (candidatas `jiff`, o `chrono` + `iana-time-zone`; sujeta a `cargo deny`) | Sólo el texto de la hora en la salida estándar del logger (`MM/dd/yyyy HH:mm:ss.SSS`): con (b) (desplazamiento fijo, UTC por defecto) no coincide con Pekko fuera de UTC. El resto de `timestamp` ya coincide para un desplazamiento fijo. | Helpers.scala:108-113 (`ZoneId.systemDefault()` capturada al cargar), Logging.scala:1009; casos TS-LOCAL-01/02 (uc-0103, uc-0104) con la zona del oráculo fijada en GMT+05:30. Sin cambio funcional respecto de 1.7.1. | bajo: sólo texto de logs; (a) añade la primera dependencia externa del crate. |
| Q-UTIL-19 — fastHash y copyUSAsciiStrToBytes con texto no ASCII dependen del algoritmo de la JVM | (c) aceptar sólo texto ASCII (`fast_hash` devuelve `None` para el resto) | `fast_hash("é")` no devuelve un valor; con (a)/(b) devolvería el de la JVM sin opciones o el de la JVM con `--add-opens`, que discrepan entre sí. No hay consumidores en producción. | Unsafe.java:73-146; UN-03 medido con JDK 17 sin `--add-opens` (sin grabar): `é` y `€` -> 1727796305, `aéb` -> 967922898, U+1F600 -> ArrayIndexOutOfBoundsException; sin consumidores en actor/src/main ni actor-typed/src/main. Sin cambio respecto de 1.7.1. | bajo: la función no tiene usos; cambiarla después no rompe nada observable. |

### P76 UTIL-EQUIVALENCIAS

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-UTIL-20 — Cierre de las filas de equivalencia (OptionVal, ConstantFun, Collections, Unused, anotaciones de API) sin tipo ni oráculo propios | (a) cerrar 016.1, 016.2, 016.18 y 019 como `done` con el equivalente documentado (`Option<T>`, closures/`std::convert::identity`, prefijo `_`, visibilidad/traits sellados/cargo-semver-checks) y sin casos grabados; cerrar 016.3 junto con ByteIterator (P04, donde se observa `next on empty iterator`) | Ninguna API nueva: un usuario del crate usa `Option`, closures e iteradores de la biblioteca estándar; no existen `OptionVal`, `ConstantFun`, `EmptyImmutableSeq` ni marcadores `@unused`/`@InternalApi` como tipos. Con (b) habría tipos propios sin consumidor | `OptionVal.scala:23-94` y `ConstantFun.scala:26-91` sin cambios observables; ⚠ `Unused.scala` no existe en 2.0.0 (eliminado en 2.0.0, no es exclusión); ⚠ `Collections.scala:22-94`: `EmptyImmutableSeq.iterator` pasa a `Iterator.empty` y aparece `IterableOps.collectToImmutableSeq` (sin consumidores en main); las 4 anotaciones (`@Target`, `@Retention(CLASS)`) sin cambios; sin caso grabado en el oráculo | bajo: son helpers internos sin comportamiento propio en Rust; el riesgo es sólo que el Owner exija caracterización con oráculo (b) y haya que añadir tipos sin consumidor |

### P03 UTIL-ESTRUCTURAS

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-UTIL-21 — Selección entre entradas `prefix*` solapadas de WildcardIndex (orden del HashMap de Scala) | (a) gana el prefijo más largo y, a igual longitud, el insertado primero | Sólo con dos entradas de despliegue cuyos prefijos con `*` abarcan el mismo elemento (`/user/a*` y `/user/ab*` para `abc`): Pekko elige la que el HashMap de Scala itera primero (depende de `String.hashCode`). [corregido 2026-11-27] Rust ya no toma la primera insertada: reproduce el orden de iteración del HashMap de Scala (`util/scala_hash_order.rs`, casos `dr-0059..dr-0136`); aceptada (c) el 2026-11-27 (`docs/decisions/owner-decisions.tsv`). | `WildcardIndex.scala:87-89` (`collectFirst` sobre `wildcardSuffixChildren: HashMap`); sin spec que lo afirme (AC-UTIL-009 A7); sin cambio respecto de 1.7.1 | bajo: sólo configuraciones solapadas, que el spec no cubre; (b) mantiene el comportamiento actual y (c) exigiría reproducir el trie de Scala. |

### P04 UTIL-BYTES

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-UTIL-22 — Charsets y Base64 de ByteString sin dependencias externas | (a) UTF-8, US-ASCII e ISO-8859-1 (con los alias medidos) y Base64 propio, sin dependencias nuevas | `ByteString::from_string_with_charset`/`decode_string` con otro charset (UTF-16, windows-1252, ...) fallan con `UnsupportedEncodingException`; el resto coincide con la JVM, incluidos el reemplazo U+FFFD de UTF-8 inválido y los mensajes de error de Base64 | `ByteString.scala:207-215,630-640` y companion; casos BS-18..BS-22 y BS-31..BS-33 (uc-0471..uc-0475, uc-0484..uc-0486); ⚠ `decodeString(charset, from, until)` es nuevo en 2.0.0 (:2905) y está cubierto (BS-20); UTF-8 con sustitutos codificados (`ED A0..BF`) se reemplaza como unidad (BS-19) | bajo: sólo si IO/SER piden un charset exótico; añadir `encoding_rs` después no rompe la API |
| Q-UTIL-23 — Excepción de índice de ByteString/ByteIterator que depende de la representación | (a) `apply`/`head`/`last` siempre `IndexOutOfBoundsException(idx)`; `ByteIterator::head` devuelve `Option` | Un programa que atrapa la excepción de `apply` sobre un valor compacto ve el texto de la JVM en Pekko (`Index 3 out of bounds for length 3`, clase `ArrayIndexOutOfBoundsException`) y sólo el índice (`3`) en Rust; el mismo valor recortado ya coincide | casos BS-08 (uc-0461, `!IndexOutOfBoundsException[3]`), BS-APPLY-1C, BS-HEAD-EMPTY, IT-01 (head agotado); ByteString.scala `ByteString1C.apply`; sin cambio respecto de 1.7.1 | bajo: sólo el texto de un error de programación |
| Q-UTIL-24 — ByteIterator: `++` entre arrays no contiguos y lecturas cortas | (a) `++` concatena sin perder datos (hoy no implementado, `partial`) y `getShort/Int/Long` con pocos bytes no consumen | Con (a) un programa que concatena iteradores de arrays distintos obtiene ambos lados; en Pekko 2.0.0 obtiene sólo el derecho. Las lecturas cortas dejan el iterador intacto (como ByteArrayIterator; el multi-fragmento consume lo disponible) | `ByteIterator.scala:61-80` (`MultiByteArrayIterator(List(this, bai)); this.clear()`); casos IT-CAT (medido, no reproducido), IT-09; ⚠ 2.0.0 añade lecturas por SWARUtil sin consumo parcial (`ByteIterator.scala:136-160`) | medio: con (b) se replica una pérdida de datos; con (a) el contrato 006.4 diverge de un defecto de Pekko |
| Q-UTIL-25 — ByteBufferCleaner (liberación explícita de buffers directos) | (a) no portar la clase: `Drop` libera de forma determinista; autorizar la exclusión de esa parte de AC-UTIL-022 | Ninguna API `clean`/`is_supported`; un buffer se libera al soltarlo | `ByteBufferCleaner.java:17-123` (clase privada del paquete; ⚠ el archivo cambió entre 1.7.1 y 2.0.0 y no se puede medir desde el oráculo); Q-UTIL-11 no autorizó esta exclusión | bajo: sólo importa a AC-IO si usa buffers directos |
| Q-UTIL-26 — Serialización de ByteString (proxy 0/1/2 y la identidad 3 nueva en 2.0.0) | (a) no implementar nada hasta AC-SER; entonces formato propio con ida y vuelta | `ByteString` no es serializable con `ObjectOutputStream` ni hay formato de red hasta AC-SER (Q-X-3 (A), Q-CFG-11) | `ByteString.scala:2146-2175` (`SerializationProxy`, `Companion`), ⚠ `ByteString2` con identidad 3 es nueva en 2.0.0 (:1071); no grabable | bajo: no hay consumidor hasta AC-SER |

### P77 UTIL-FRONTERAS

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-UTIL-27 — Cierre de las filas de frontera Java/Scala (FutureConverters, OptionConverters/FunctionConverters/JavaDurationConverters, ccompat) eliminadas en 2.0.0 | (a) cerrar 018.1, 018.2 y 018.3 como `done` con el equivalente documentado (un único `Future`, `Option<T>`, closures, `TryFrom<std::time::Duration> for Timeout`), marcadas `eliminado en 2.0.0` y sin tipos propios | Ninguna API nueva: un usuario del crate usa `Future`, `Option` y closures de Rust; no existen `FutureConverters`, `OptionConverters`, `FunctionConverters`, `JavaDurationConverters` ni `ccompat`. `Timeout::try_from(std::time::Duration)` ya reproduce `Timeout.create` (rango y mensaje de desborde). La conversión inversa Timeout -> duración Java no se crea aquí: la pedirán las filas consumidoras. Con (b) habría conversores sin equivalente en Pekko 2.0.0 | ⚠ `util/FutureConverters`, `OptionConverters`, `FunctionConverters`, `JavaDurationConverters`, `ccompat` y `compat/Future` ya no existen en 2.0.0 (`actor/src/main/mima-filters/2.0.x.backwards.excludes/{future-converters,javaapi-option,function-converters,java-duration-converters,remove-scala-2.12-support}.excludes`); lo que queda es `scala.jdk.*` (`OptionalUtil.java:21,38`); casos grabados `uc-0537`..`uc-0549` (FR-DUR-01..13) y TO-NEG-04/05 para `Timeout.create` | bajo: los conversores no existen en 2.0.0 y no tienen comportamiento propio; el único riesgo es que el Owner exija la conversión Timeout -> duración Java aquí y no en las filas consumidoras |

### P07 CFG-HOCON

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-14 — Includes de HOCON sin classpath (`include "x"`, `classpath()`, `url()`, `file()`, `required()`) | (a) recursos embebidos que pasa quien llama + `file()` del sistema de archivos; `url()` no se admite | Un `include` que la JVM resolvería por classpath se ignora o, con `required`, falla con el texto medido; `required(file(..))` usa un texto sin medir | Casos grabados INC-01..04 (Typesafe Config 1.4.9 con Pekko 2.0.0); `reference.conf:11` `include "version"` | bajo: los reference.conf de Pekko sólo incluyen `version` |
| Q-CFG-15 — Descripción de origen de los valores en errores y en el render (`String: N`, archivo, `env variables`) | (c) formato de Typesafe para texto y entorno (medido); `<ruta>: N` para archivos sin medir | Los textos de `ConfigError::message()` y de `Settings.toString` (`# String: N`, `# env variables`) | Casos grabados RW-01..06 y todos los errores de getters (línea de origen) | medio: el texto es visible en cada error de configuración; con (b) cambian todos |
| Q-CFG-16 — Sobrescritura por variables de entorno con prefijo (completa Q-CFG-6 (a), que no fija el prefijo) | (a) sólo `${VAR}` / `${?VAR}`; sin sobrescritura automática | Un despliegue no puede cambiar claves sin editar el archivo; `Config::load` no lee variables con prefijo | Casos SUB-08, SUB-09; Typesafe sólo ofrece `CONFIG_FORCE_*` con una propiedad de sistema | bajo: punto de entrada añadible sin romper la config explícita |
| Q-CFG-30 — Dígitos de Double.toString en el render de números (JDK 17 no siempre da la cadena más corta) | (a) aceptar la diferencia de 16-17 cifras | La última cifra de un literal de 16-17 cifras puede diferir de JDK 17 en el render | D-BUG-01 (refinement-01): el render de un número muestra su valor (Typesafe: un double entero que cabe en long se muestra como long; el resto con Double.toString de Java). Rust usa los dígitos más cortos que identifican el double, con la regla de 2 cifras de Java para 1 dígito. Medido con 380 849 doubles aleatorios no enteros contra Double.toString de JDK 17: 362 (0,09 %) difieren, todos con 16-17 cifras significativas (JDK 17 emite a veces un dígito de más; arreglado en JDK 19). | bajo: sólo texto de render de literales extremos |

### P01 PATH (refinamiento 01)

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-PATH-7 — `Address::parse` con octeto IPv4 embebido fuera de rango: NumberFormatException de Pekko vs MalformedURLException | (a) error que distinga NumberFormat de MalformedUrl (cambia la firma pública de `Address::parse`) | `Address::parse("pekko://sys@[::1.2.3.99999999999]:1")` da MalformedURLException; Pekko lanza NumberFormatException (`Error at index 9 in: "99999999999"`) | Oráculo AD-NFE-01/02 (medido); `ActorPath::from_string` ya coincide | Quien capture el tipo de error de `Address::parse` verá otra clase; si se deja como está, la diferencia sigue sin documentarse |

### P08 CFG-AJUSTES

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-17 — Texto, tipo y lugar del error de `serialize-messages=on` / `serialize-creators=on` (concreta Q-CFG-11, aceptada con cambios) | (a) `ConfigurationException` `pekko.actor.serialize-messages=on is not supported yet: the serialization checks need the serialization module (AC-SER).`, devuelta por `Settings::new` después de todos los demás errores | Sólo el texto de un arranque con la opción en `on`; Pekko las acepta, así que los tres casos del oráculo con `on` no se comparan | Casos `SET-SER serialize-messages = on`, `serialize-creators = on` y las dos (`ok SerializeAllMessages=true ..`); `ActorSystem.scala:428-431` | bajo: sólo el texto de un error de arranque |
| Q-CFG-18 — Mensajes de `checkValid` que dependen del orden de un HashMap de la JVM y del origen de una clave ausente | (a) conservar el texto de Rust (claves ordenadas, origen de la raíz) y documentarlo como divergencia de texto | `expecting: object with keys [..]` lista las claves en otro orden que la JVM y `No setting at ..` lleva otro `String: N`; la categoría (`ValidationFailed`) y la clave citada coinciden | Medido, no grabado: `[lifecycle, unhandled, receive, fsm, router-misconfiguration, autoreceive, event-stream]` y `String: 783:` / `String: 3-112:` / ruta del jar según el objeto padre | bajo: sólo texto de errores de configuración; con (b) hay que simular el HashMap de Java |
| Q-CFG-19 — Reference contra el que `Settings::new` valida (¿incluye el de pekko-actor-typed?) | (a) sólo el de `pekko-actor` mientras `rakka-actor-typed` no aporte el suyo | Una configuración de Typed sin las claves de typed (`pekko.use-slf4j`, ..) no se rechaza hasta que Typed pase su reference | `ActorSystem.scala:396-403` (`defaultReference` de todo el classpath); la base de los casos `SET-*` es typed sobre actor | bajo: reversible; Typed pasaría su reference (b) |

### P09 CFG-ENTORNO (AC-CFG-016, AC-CFG-008, AC-CFG-015)
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-31 — Error de un nombre de clase no registrado: ClassNotFoundException que lleva el nombre (corrige la redacción de Q-X-2 y de Q-CFG-9 (a)) | (a) dos capas: el registro devuelve `ClassNotFound` con el nombre; cada consumidor lo transforma como Pekko (el proveedor lo propaga sin envolver; Dispatchers lo envuelve en `ConfigurationException` y la creación de un `MailboxType` en `IllegalArgumentException` cuando se implementen). Se mantienen Q-X-2 (A) y Q-CFG-9 (c) | Un proveedor desconocido, `remote` o `cluster` falla con `ClassNotFoundException` y el FQCN como mensaje, como en Pekko; cada consumidor que Pekko envuelve conserva su tipo (`ConfigurationException` en Dispatchers, `IllegalArgumentException` al crear un `MailboxType`; `Dispatchers.scala:274-281`, `Mailboxes.scala:235-243`). El configurador de `guardian-supervisor-strategy` tampoco envuelve (`MBX-GRD-06`: `ClassNotFoundException`); Rakka devuelve `ConfigurationException` (Q-X-2, cuyo «como en Pekko» es inexacto) y AC-SYS-008 queda `partial` | ⚠ Q-X-2 y Q-CFG-9 (a) dicen `ConfigurationException`; `ActorSystem.scala:996-1011` relanza la excepción del `Try` sin envolver y `ReflectiveDynamicAccess.scala:44` usa `Class.forName`. Medido con el oráculo (casos `da-0014..da-0017`): `foo.NonExisting`, `RemoteActorRefProvider` y `ClusterActorRefProvider` lanzan `ClassNotFoundException [<fqcn>]`; `LocalActorRefProvider` crea el sistema | Si el Owner prefiere (b) (`ConfigurationException` literal), el registro y el proveedor envuelven el error: es una diferencia deliberada con Pekko y el oráculo no la confirma |
| Q-CFG-32 — BootstrapSetup sin classLoader ni defaultExecutionContext (campos de la JVM sin equivalente en Rust) | (a) solo `config` y `actorRefProvider` por ahora; `defaultExecutionContext` se añade con AC-DSP-006 | No existen `withClassloader` ni `withDefaultExecutionContext`; el resto de `BootstrapSetup` se comporta como Pekko | `ActorSystem.scala:160-178` (cuatro campos) y `:278-281` (su uso). Casos del oráculo BS-15 y BS-16 (no producidos por Rust): ambos withers devuelven una copia que guarda el valor | Si el Owner prefiere (b), `BootstrapSetup` guarda tipos opacos sin efecto; si (c), exclusión explícita de dos campos |
| Q-CFG-33 — Orden y nombres de `ActorSystemSetup.toString` | (a) orden de inserción siempre y `Setup::class_name()` por tipo | Con cuatro setups o menos el texto coincide con Pekko; con más, el orden de Pekko (HashMap por `Class.hashCode`) no es reproducible | `ActorSystemSetup.scala:94`; casos TS-03..TS-06 del oráculo (orden de inserción, un setup reemplazado conserva su posición) | Si el Owner prefiere (b) o (c), cambia solo el texto de diagnóstico |
| Q-CFG-34 — Un `Custom` de `BootstrapSetup.withActorRefProvider` se lee por su `identifier` y queda como el nombre de clase `custom` (bug de Pekko 2.0.0) | (a) reproducir el comportamiento de Pekko 2.0.0, con un comentario en el código que lo marca como paridad deliberada | Un proveedor personalizado solo es utilizable por configuración de texto, no por `BootstrapSetup`, como en Pekko 2.0.0 | `ActorSystem.scala:118` (`Custom` tiene identifier `"custom"`), `:411-414` (el proveedor del setup se lee con `.map(_.identifier)`) y `:417` (`ProviderSelection(providerSelectionSetup)`); caso grabado as-0037 (PR-06): `identifier=custom ProviderClass=custom` | Si el Owner prefiere (b), se conserva el FQCN del `Custom` del setup: diferencia deliberada con Pekko que el oráculo no confirma |

### Transversal (oráculo)
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-19 — Fijar el oráculo en JDK 21 (o 25 LTS) y regrabar todo el corpus, para dejar de mezclar JDK 17 y 21 | (b) pasar todo a JDK 21 y regrabar (alternativas: (a) seguir en 17 con excepciones por familia; (c) JDK 25 LTS) | Los esperados que dependen de la JDK pueden cambiar al regrabar; el corpus deja de mezclar JDK 17 y 21 | #266 (77 casos regrabados con JDK 21: 70 idénticos, 7 distintos), Q-CFG-30 (render de doubles de JDK 19+), Q-X-16 | Una regrabación completa puede mover esperados que hoy pasan; hay que revisar cada diferencia contra la fuente de Pekko 2.0.0 antes de aceptarla |
| Q-X-20 — Veredictos del gate MILESTONE: PASS, INCOMPLETE, FAIL, ERROR y CANCELLED | (a) PASS sólo con todos los controles completos; INCOMPLETE con mutantes pendientes; FAIL ante un sobreviviente sin clasificación justificada y revisada; ERROR ante un fallo de compilación, arnés o parche (nunca DETECTED); CANCELLED con los checkpoints válidos conservados (alternativas: (b) aceptar la corrida parcial como cumplimiento; (c) corrida exhaustiva obligatoria sin presupuesto) | Sólo la clasificación del resultado del gate MILESTONE y qué puede citar un PR de hito: una corrida limitada deja de poder presentarse como regresión completa. | PR #310: build 7 s y replay 132 s por mutante (~7,5 h para 206, cancelado por costo); el runner con presupuesto sale con 0/1/2/3, mapeados a PASS/FAIL/ERROR/INCOMPLETE; no se contrasta con Pekko (es política de verificación). | bajo: es reversible; el riesgo de (b) es dar por cumplida una regresión que no se ejecutó. |
| Q-X-21 — Paridad observable estricta con Apache Pekko 2.0.0 (sin divergencias por conveniencia) | (a) sustituye Q-CFG-35 (a), Q-CFG-36 (a) y Q-UTIL-21 (a) por reproducir el comportamiento de Pekko | Desaparecen las diferencias conocidas de P10 (orden de colisiones de `deployment`, precedencia de `prefix*`, `toString` de `Deploy`); lo que dependa de P37/ActorSystem queda bloqueado, no aceptado | Instrucción literal del Owner 2026-11-20; fichas Q-CFG-35, Q-CFG-36, Q-UTIL-21 | Coste alto: emular el orden de `HashSet` de Java y del `HashMap` de Scala y el `hashCode` de `ConfigValue`; riesgo de acoplarse a internos, mitigado con fuzz diferencial |
| Q-X-22 — Selección de mutantes y reutilización de evidencia en el nivel PR (enmienda a Q-X-20) | (A) R1 + R2 + R3 | Sólo qué mutantes ejecuta el nivel PR y qué resultados reutiliza; MILESTONE no cambia. | No toca el contrato de Pekko (política de verificación) | Que un mutante omitido hubiera sobrevivido |
| Q-X-23 — Enmienda temporal: mutation testing obligatorio suspendido en el nivel PR | (a) sólo MILESTONE ejecuta mutantes mientras dure la excepción | El gate PR informa PENDING con los mutantes no ejecutados | No toca el contrato de Pekko (política de verificación) | Un mutante que habría sobrevivido no se detecta hasta el hito |
| Q-X-31 — Mutation testing incremental de SimLab: sustituye el catálogo, las campañas y la suspensión Q-X-23 | (a) por instrucción del Owner del 2026-12-07 | Los gates PR y MILESTONE ya no ejecutan ni listan mutantes; el revisor decide cuándo correr scripts/mutate | No toca el contrato de Pekko (política de verificación) | Un defecto que el revisor no elija no se prueba con mutantes |
| Q-X-32 — Presupuesto de mutation testing incremental y excepción puntual del 2026-12-08 | (a) por instrucción del Owner del 2026-12-08 | Qué se carga a los 600 s; la excepción vale sólo para 047cbb53 | No toca el contrato de Pekko (política de verificación) | Que la excepción se tome como precedente |
| Q-X-33 — Presupuesto de certificación del gate de PR: objetivo 300 s, operativo 600 s, máximo absoluto 900 s | (a) por instrucción del Owner del 2026-12-09 | El gate PR de 601 a 900 s queda BLOCKED salvo excepción; gate más campaña, 900 s | No toca el contrato de Pekko (política de verificación) | Que un gate lento se acepte sin corregir su causa |
| Q-X-34 — Reescribir la historia no recupera presupuesto de mutantes: restricción procedimental, no técnica | (a) por instrucción del Owner del 2026-12-09 | Un rebase o amend puede excluir el consumo registrado de scripts/mutate; está prohibido por política, sin mecanismo nuevo | No toca el contrato de Pekko (política de verificación) | Que se tome como garantía técnica |

### P10 CFG-DEPLOY (AC-CFG-013, AC-CFG-012.2, AC-CFG-012.1)
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-35 — `toString` de `Deploy`: formato de `Config.toString`, orden de los tags y texto del router | (a) `Display` con el formato exacto de Pekko (claves ordenadas, tags en orden de inserción hasta 4 y ordenados desde 5, router por nombre de clase hasta P37) | `toString` de un `Deploy` coincide con Pekko salvo con más de 4 tags y con routers reales | `Deployer.scala:163`; medido en la JVM: `Deploy(/a, Config(SimpleConfigObject({"a":5,...})), NoRouter, NoScopeGiven, , , Set())`, claves ordenadas, JDK 17 y 27 idénticos | Un texto distinto en un mensaje de diagnóstico; no afecta a los datos |
| Q-CFG-36 — Orden en que `Deployer` despliega entradas de `pekko.actor.deployment` con el mismo path | (a) orden alfabético de claves, gana la última (temporal, autorizado) | Con claves en colisión (barra final, clave sin `/` inicial) puede ganar otra entrada que en Pekko | `javap`: `SimpleConfigObject.entrySet()` = `HashSet` de entradas; 99 conjuntos, 53 divergencias; el ganador depende también de los valores | Una configuración con claves ambiguas se resuelve distinto que en Pekko |
| Q-MBX-11 — Creación asíncrona de actores y rechazo del executor en `Dispatcher.attach` | (b) como destino de paridad (la creación síncrona actual es transitoria, no una desviación aceptada), en rebanadas A (tipos `RepointableActorRef`/`UnstartedCell` sin conectar), B (conectar `attach_child` en la ruta asíncrona `system.actorOf`; `context.actorOf` es síncrono en Pekko) y C (rutas de fallo) | En Pekko la ruta de usuario devuelve el ref, el supervisor falla ante un rechazo y el actor nuevo queda sin arrancar; Rakka crea de forma síncrona (ruta `async=false`) | Oráculo MBX-RJ-05 y MBX-UC-01..04 (5 ejecuciones idénticas); `RepointableActorRef.scala:38-325`; `Children.scala:279-352` | La rebanada B cambia el momento de arranque de todos los actores |
| Q-MBX-12 — Selección de mailbox por id: registro programático mínimo, ids `bounded`/`bounded-capacity:N` y override de los ids integrados | (a) Registro programático en `Settings.mailboxes` (sin FQCN ni HOCON; Q-X-2 y Q-CFG-9 (c)). IDs soportados: `unbounded` (siempre `UnboundedMailbox`, como en Pekko), `pekko.actor.default-mailbox` (`UnboundedMailbox` salvo que se registre otro tipo; sólo afecta a la selección explícita: un actor sin selección sigue creando `UnboundedMailbox`) y cada id registrado con `Mailboxes::register`. IDs temporalmente NO soportados: `bounded` y `bounded-capacity:N`, que Pekko resuelve a `BoundedMailbox` (bloqueante); aquí dan `ConfigurationException "Mailbox Type [id] not configured"` y dependen de Q-MBX-1 (BoundedMailbox bloqueante y push timeout). Limitaciones: la causa del error se guarda como texto (`ActorError` no tiene `source()`); el id de dispatcher del mensaje es fijo (`pekko.actor.default-dispatcher`) hasta que `Props` pueda elegir dispatcher; `Deploy.mailbox` no interviene en la creación. Tareas para eliminar las divergencias: (1) tras Q-MBX-1, resolver `bounded` y `bounded-capacity:N` en `Mailboxes::lookup` con casos de oráculo; (2) que los actores sin selección consulten `pekko.actor.default-mailbox`; (3) cablear `Deploy.mailbox` y el id de dispatcher en `attach_child`; (4) conservar la causa tipada con `source()`; (5) ids por configuración HOCON (Q-CFG). No toca `requirements` (Q-MBX-2). Sigue `proposed`; AC-MBX-014 permanece `partial`. | Un id registrado da su cola al actor; un id inexistente hace fallar `actorOf` con `ConfigurationException` como Pekko; `bounded`/`bounded-capacity:N` fallan aquí y en Pekko resuelven | Oráculo MBX-ID-01..03; `Mailboxes.scala:105,157-200,214-230`; `ActorRefProvider.scala:690-725`; `Children.scala:279-350` | Un usuario que espere `bounded-capacity:N` recibe un error en lugar de un mailbox bloqueante |
| Q-MBX-13 — Requisitos de cola del actor (`RequiresMessageQueue`): `MessageQueueSemantics` abierto, declarado por el tipo del actor, con tabla de bindings en `Mailboxes` (sólo selección) | (a), implementada en borrador (Slice 3). API pública nueva: `MessageQueueSemantics` (`UNBOUNDED`, `BOUNDED`, `new(nombre)`), `Actor::required_message_queue`, `Mailboxes::{bind_requirement, lookup_by_queue_type, UNBOUNDED_QUEUE_BASED_ID}`, `MessageQueueSemantics::MESSAGE_QUEUE` y `Settings::mailbox_requirement` (requisito del dispatcher por defecto). Limita la extensibilidad: la identidad es un `&'static str`, dos crates pueden chocar si eligen el mismo nombre. No cubre `ProducesMessageQueue` ni `verifyRequirements` (Slice 4), los dispatchers elegibles por `Props` (el requisito sólo existe para el dispatcher por defecto, `Settings::mailbox_requirement`) ni el `mailbox-type` propio del dispatcher, la tabla por HOCON ni los bindings por defecto de bounded/deque/control-aware (necesitan sus mailboxes, Q-MBX-1). Concreta la parte de selección de Q-MBX-2; no la acepta. AC-MBX-013/014 siguen `partial`. | El actor que declara qué cola necesita recibe el mailbox enlazado a esa semántica; sin binding, `actorOf` falla como en Pekko. No se valida que la cola cumpla el requisito (Slice 4) | Oráculo MBX-REQ-01..03 y sonda con 11 escenarios (Pekko 2.0.0, JDK 17): el actor con requisito recibe el mailbox enlazado en `pekko.actor.mailbox.requirements` y no el default; un requisito sin binding hace fallar `actorOf` con `ConfigurationException "Mailbox Mapping for [interface T] not configured"`; el id del Props o del Deploy gana al requisito; el id vacío lo deja actuar. `Mailboxes.scala:76-96,110,117-130,157-212`; `ActorMailboxSpec.scala:224-234` (marcador de usuario `MCBoundedMessageQueueSemantics`). | Un crate que defina su propio requisito con un nombre ya usado por otro recibe su mailbox; el id de Props o de Deploy no queda afectado |
| Q-MBX-14 — Capacidades de cola: `ProducedQueue` (declaradas por el tipo) y `MessageQueue::satisfies` (efectivas), con el subtipado entre marcadores listado por el tipo (sólo verificación) | (a) `ProducedQueue` + `MailboxType::produced_queue` + `MessageQueue::{satisfies, class_name}`; `MessageQueueSemantics` sigue abierto (alternativas: (b) relación `extends` en `MessageQueueSemantics`, que modificaría Q-MBX-13; (c) un trait por marcador, descartada) | `verifyRequirements` y `Dispatch.init` de Pekko se reproducen (MBX-CMP-01..03, MBX-GRD-01 idénticos al oráculo); quien declara una cola debe listar los marcadores que ésta extiende | `Mailboxes.scala:137-153,157-204`; `Dispatch.scala:78-103`; `ActorRefProvider.scala:318-345,543-606` | Un tipo que lista mal sus marcadores es rechazado o aceptado mal; los nombres de clase de los mensajes son rutas de tipo Rust |
| Q-MBX-15 — Cómo se llega a `enqueueFirst` desde una cola de mailbox: `MessageQueue::as_deque` y el trait `DequeBasedMessageQueue` | (a) `MessageQueue::as_deque() -> Option<&dyn DequeBasedMessageQueue>` (por defecto `None`); (b) `enqueue_first` con valor por defecto en `MessageQueue`; (c) downcast con `Any` | Sólo la forma de la API; el orden observable es el de Pekko | Mailbox.scala:600-622; oráculo MBX-DQ-01 | Cambiar la forma después rompe a quien implemente colas deque |
| Q-MBX-16 — El `within(30.seconds)` del ping-pong patológico mide rendimiento: ¿gate o medición aparte? | (a), implementada provisionalmente: el test por defecto afirma las 2.000.000 entregas y la parada; cada 10 s muestrea el contador y falla si no creció (un cuelgue se informa a los 10-20 s aprox.), **sin ninguna cota superior de duración**; los 30 s quedan en dos tests `#[ignore]` que se ejecutan a pedido (alternativas: (b) mantener los 30 s como gate; (c) (a) más cambiar la espera de `ThreadPool` y volver a evaluar (b)) | Una regresión de rendimiento que no cuelgue nada ya no hace fallar `cargo test` ni los gates; el gate `test` no fija timeout, así que una ejecución degradada pero con avance lo detiene en lugar de hacerlo fallar | MailboxConfigSpec.scala:322-329; docs/evidence/mailbox-single-consumer.md | El rendimiento del dispatcher puede degradarse sin que un gate lo note, y un gate puede quedar detenido indefinidamente |
| Q-MBX-17 — Qué fallos de la cola del usuario se atrapan al enviar y durante un turno | (a), implementada provisionalmente: todo panic o `Throwable` desenrollado (alternativa: (b) dejar escapar los fatales al enviar y, en un turno, terminar el proceso (default) o el sistema) | El default de Pekko es `jvm-exit-on-fatal-error = on`: un error fatal en un hilo del pool durante un turno termina la JVM; sólo con `off` se llama `terminate()`. Al enviar llega al emisor. Rakka lo informa y sigue | `Dispatch.scala:136-171`; `ActorSystem.scala:875-897`; `reference.conf:90` | Alto: un proceso que Pekko habría terminado sigue funcionando |
| Q-MBX-18 — Política de rendimiento del ping-pong tras corregir la contención del `ThreadPool` (reevaluación pedida en Q-MBX-16) | (a), propuesta y sin aplicar: mantener el `within(30.seconds)` original en el gate habitual, nunca en QoS background, y medir antes/después en los cambios de `dispatch/` o de la planificación, en MILESTONE y antes de un release (alternativa: (b) los 30 s sólo como medición) | Una medición fallida bloquea el paso del PR a listo y su fusión, el MILESTONE y el release; no se reintenta hasta que pase | `MailboxConfigSpec.scala:322-329`; `docs/evidence/dispatcher-queue-contention.md` (una sola máquina; sin Linux, pocos núcleos ni builds concurrentes) | Un gate compartido o un hardware más lento podría fallar por carga y no por el código |
| Q-MBX-19 — Visibilidad del mensaje de capacidad negativa a nivel de cola (`BoundedNodeMessageQueue`) | (a), propuesta y sin implementar: hacer pública la cola con un constructor que rechace la capacidad negativa con "AbstractBoundedNodeQueue.capacity must be >= 0" (alternativa: (b) mantenerla privada y excluir ese mensaje de AC-MBX-008) | En Pekko la clase es pública y quien la construye directamente recibe ese mensaje; en Rakka no se puede construir | `AbstractBoundedNodeQueue.java`; `Mailbox.scala:435-466,707-724` | (a) amplía la API pública; (b) deja una diferencia observable aceptada |
| Q-MBX-20 — Una clase de `pekko.actor.mailbox.requirements` que es de la aplicación no se puede comprobar | (a), implementada provisionalmente: se rechaza lo que se sabe que no existe (nombres `org.apache.pekko.` desconocidos y claves sin comillas) y se acepta cualquier otro nombre (alternativas: (b) rechazar todo nombre desconocido; (c) registro de semánticas dado al crear el sistema) | Un nombre de aplicación mal escrito arranca el sistema donde Pekko lanza `ConfigurationException` | `Mailboxes.scala:76-98`; `tests/classic_system_from_config.rs`; caso `si-required-queue` | (b) impide configurar semánticas propias; (c) añade API |

### Classic: DeathWatch e Identify
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-DW-3 — Igualdad de los mensajes custom de `watchWith` | (a) cota `PartialEq + Any`: iguales si coinciden el tipo y `eq` (alternativas: (b) identidad del `Arc`; (c) otra relación) | Decide cuándo re-vigilar lanza `IllegalStateException`; `1 == 1L` de Scala no se reproduce | `DeathWatch.scala:122-131` | Cambiarlo después cambia la firma pública de `watch_with` |
| Q-DW-4 — Texto de `[Some(x)]` en la `IllegalStateException` de `watch` / `watchWith` | (a), implementada provisionalmente: `String`/`&str` por valor y cualquier otro tipo por su nombre Rust (alternativas: (b) exigir `Debug` en `watch_with`; (c) omitir los valores) | Con mensajes que no son cadenas el texto difiere de Pekko; clase, refs, `None` y mensajes de cadena coinciden | `DeathWatch.scala:125-131`; oráculo 2.0.0 (`ww-rejects`) | (b) añade una cota pública a la firma de `watch_with` |
| Q-REF-7 — `Identify` enviado a `deadLetters` sin sender | (a) publicarlo como `DeadLetter` (alternativas: (b) descartarlo; (c) panic) | `tell` no falla donde Pekko lanza `NullPointerException` | `ActorRef.scala:708-710`; oráculo 2.0.0 | Bajo: sólo un envío sin destinatario de la respuesta |
| Q-REF-8 — `ActorSelection` con un `#uid` que no es un número (`c#abc`, `c#`) | (a), implementada provisionalmente: no coincide con nadie, como un nombre inexistente (alternativas: (b) fallar en `tell` (panic o `Result`)) | Pekko lanza `NumberFormatException` desde `tell`; aquí el mensaje acaba en dead letters | `Children.scala:230-244`; `ActorCell.splitNameAndUid`; sonda 2.0.0: relativa, absoluta, URI y path inexistente lanzan `For input string: "abc"` | Un path mal formado pasa por un actor ausente, y el `DeadLetter` lleva como destinatario un path con `#x` dentro del nombre (`pekko://sys/user/nope#x`), forma que el constructor de `ChildActorPath` prohíbe (AC-PATH-016) |
| Q-REF-9 — `Identify` sin sender enviado por `ActorSelection` (sin destino, bajo `/deadLetters` o a `/deadLetters`) | (a), implementada provisionalmente: se publica como `DeadLetter`, igual que Q-REF-7 (alternativas: (b) descartarlo; (c) panic) | `tell` no falla donde Pekko lanza `NullPointerException` | `ActorRef.scala:673-676,708-710`; sonda 2.0.0: `NullPointerException` en los tres casos | Un `Identify` sin remitente pasa inadvertido |
| Q-REF-10 — Mensaje suprimido (`DeadLetterSuppression`) a una selección sin destino | (a), implementada provisionalmente: no se publica nada (alternativas: (b) publicar `SuppressedDeadLetter`, que ya existe en los demás caminos) | Pekko publica `SuppressedDeadLetter` (observable en el event stream); aquí no hay evento. Mantiene `partial` AC-REF-014, AC-CELL-011 y AC-REF-016 | `ActorRef.scala:683-699`; sonda 2.0.0: `PoisonPill` a `/user/missing` y `/deadLetters/x` publica `SuppressedDeadLetter` | Quien escuche esos eventos no ve nada |
| Q-REF-11 — `ActorSelection` con muchos niveles con comodin | (a), implementada provisionalmente: la entrega usa una pila propia y termina (alternativas: (b) fallar al superar una profundidad fija (panic o `Result`)) | Donde Pekko lanza `StackOverflowError` (capturable) desde `tell`, aqui el mensaje se entrega; recursar en Rust abortaria el proceso | `ActorSelection.scala:208-271` (`deliverSelection` se llama a si mismo por coincidencia no final) | Un path enorme ocupa tiempo y memoria en el hilo que envia, sin error |
| Q-REF-12 — `deadLetters` suscrito al canal `DeadLetter` de su propio event stream | (a), implementada provisionalmente: no se le entrega ningún evento `DeadLetter`, por cualquier canal, `AllDeadLetters` incluido: se filtra por el tipo del evento (alternativas: (b) recursar hasta una profundidad fija; (c) rechazar la suscripción) | Pekko lo reenvía a sí mismo hasta `StackOverflowError` desde `tell`, los demás suscriptores reciben antes entre cero y miles de copias según el orden de suscripción (sonda: un listener suscrito antes de deadLetters recibió 2193; suscrito después, 0); aquí cada uno recibe el evento una vez y no hay error. Dos sistemas suscritos mutuamente siguen recursando | `ActorRef.scala:708-715`; `EventStream.scala:51-54`; sonda 2.0.0 | Bajo: una suscripción sin uso práctico |
| Q-REF-13 — Acreditación de `child`/`getChild`/`findChild`/`children` donde la API de Rakka difiere | (a), conducta actual: Rakka sólo tiene `child() -> Option`; `getChild`/`findChild` se acreditan por la fuente y, para `findChild` de un hijo existente, por el golden oracle-only `MBX-AC-01` (`childFound=true`, asegurado en Rust con `child()`); ningún caso graba `getChild` ni `findChild` de un nombre ausente, y un arnés Rust sólo podría copiar el resultado de `child()` en los tres, copias que no son evidencia; un nombre reservado se acredita con evidencia indirecta (`actorSelection` directa y con comodín, no `ActorContext`, y el test del contenedor); sin lectura desde fuera del actor (alternativa: (b) alias y API de lectura externa) | El código de Pekko que lee `context` desde otro hilo (que Pekko declara no thread-safe) o de forma reentrante durante `actorOf` no tiene equivalente | `Children.scala:46-57` (`child = Option(getChild)`, `findChild = Optional.ofNullable(getChild)`); `ActorCell.scala:157-167` (advertencia: `children` y `child` no son thread-safe); casos `cn-existence-of-children`, `cn-reserved-name` | Bajo: AC-REF-010 queda `partial` hasta la respuesta |

### Classic: errores de los hooks del ciclo de vida
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CELL-6 — Nombre de clase de un mensaje de usuario en el texto de `PreRestartException` | (a) `class ?` (alternativas: (b) que el mensaje aporte su nombre; (c) registro por tipo) | Sólo `&str`/`String`, `Kill`, `ActorIdentity`, `Terminated` y `Failed` llevan la clase de la JVM. Todo lo demás es `class ?`: tipos de usuario (Pekko `class com.example.Foo`), primitivos en caja como `i32` (Pekko `class java.lang.Integer`) y los eventos `DeadLetter`, `UnhandledMessage`, `ErrorEvent`, `WarningEvent` | `Actor.scala:225-236`; casos `he-pre-restart*` | Bajo: sólo el texto de un `Error` publicado |
| Q-CELL-7 — Invocar el `preRestart` por defecto desde un override | (b) helper público (alternativas: (a) repetir sus tres pasos, conducta actual) | Rust no tiene `super.preRestart`: hoy un override repite `unwatch` + `stop` de cada hijo y `post_stop`; si omite `unwatch`, la instancia nueva recibe `Terminated` o el mensaje de `watchWith` | `Actor.scala:627-633`; casos `ur-calls-super`, `ur-no-super*` | (a): un override queda desfasado respecto del default; (b): API pública sin equivalente directo en Pekko |

### Classic: constructor de actores
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CELL-8 — La fábrica de `Props` no recibe `ActorContext` | (a) que la fábrica reciba el contexto de la celda en creación (alternativas: (b) aceptar la divergencia y crear los hijos en `pre_start`; (c) dejar las aserciones bloqueadas) | Un actor Rust no puede crear hijos en su constructor, así que los specs que lo hacen no se portan 1:1 (AC-CELL-007.2, AC-CELL-013.2, AC-SUP-011) | `SupervisorMiscSpec.scala:86-99`; `SupervisorHierarchySpec.scala:861-912` | (a) cambia la API de `Props` |
| Q-CELL-9 — Qué fallos del SPI de mailbox se atrapan al crear un actor | (a), implementada provisionalmente: todo panic o `Throwable` desenrollado (alternativa: (b) volver a lanzar los de clase fatal) | Pekko sólo atrapa `NonFatal`: un error fatal escaparía en lugar de acabar en `ConfigurationException` o `ActorInitializationException` | `ActorRefProvider.scala:721-726`; `RepointableActorRef.scala:112-121` | Bajo: sólo un `Throwable` con clase de error de la JVM lanzado a propósito |
| Q-CELL-10 — Alcance de «no reutilizar instancias potencialmente inconsistentes» (condición de Q-CELL-9) | (a), conducta actual: una instancia cuya construcción o inicialización falló no recibe mensajes ni se reanuda; una cuyo `class_name` lanzó se usa, y las que un restart retiene reciben `postStop` y `supervisorStrategy` (alternativas: (b) tratar el panic de `class_name` como fallo de creación o de restart; (c) no volver a usar ninguna instancia que se haya desenrollado) | (a): un actor con mutabilidad interior puede seguir con el estado que su `class_name` dejó a medias; (c) impediría `Resume` y el `postStop` de las instancias retenidas, que Pekko hace | `ActorCell.scala:748-753`; `FaultHandling.scala` (`Resume`, `finishRecreate`); `tests/classic_class_name_panic.rs` | Bajo para `class_name`; (c) cambiaría la semántica de supervisión |
| Q-CELL-11 — Marca `NoStackTrace` de `DeathPactException` y `ActorKilledException` | Recomendada (b), que las dos clases respondan `is_a("scala.util.control.NoStackTrace")`; aceptada con cambios por el Owner (2026-11-28, registrada el 2026-11-28): (b), conservando la semántica observable del decider y con las diferencias de logging trazadas y no excluidas; implementada (alternativas: (a) sin marca; (c) modelar interfaces en `Throwable`) | Un decider con `case _: NoStackTrace` atrapa el death pact y el `Kill`; el envío fallido de un `NoStackTrace` repite su mensaje; lo declarado con ese nombre en `with_superclasses` sigue contando; el formato de la traza queda en Q-EVT-8 | `Actor.scala:177,281-284`; `dungeon/Dispatch.scala:143-146`; casos `nst-*`, `MBX-TQ-08..09`; `tests/classic_no_stack_trace.rs` | Bajo: sólo quien clasifique por esa interfaz |
| Q-EVT-8 — Formato de la causa `NoStackTrace` en los loggers (`stackTraceFor`) | (a) reproducirlo en AC-EVT-017: ` (clase: mensaje)` en lugar de la traza, sin implementar (alternativas: (b) excluir el sufijo; (c) fijarlo junto con el formato de salida de Q-EVT-2) | Rakka no tiene formateador ni trazas de pila, pero el informe reentrante de un fallo de despacho (`crates/rakka-actor/src/event/mod.rs:167-172`) imprime `[ERROR] [src] message (causa)`: con mensaje nulo en la causa imprime `(clase)` donde Pekko imprime `(clase: null)`. Las diferencias de logging no se excluyen | `event/Logging.scala:1164-1174`; sin caso grabado | Quien porte `StdOutLogger` debe llevarlo |
| Q-DW-5 — Accesor público `dead` de `DeathPactException` | Recomendación inicial (a); decidida por el Owner (2026-11-28, registrada): aceptada con cambios, alternativa (b); implementada como carga tipada privada con el accesor `dead()` (alternativas: (a) sólo un campo y un accesor; (b) carga tipada; (c) sin accesor) | Un decider extrae el actor muerto (`case DeathPactException(ref)`) y la carga entra en la igualdad. Misma aserción que AC-SUP-017 A3 | `Actor.scala:281-284`; `DeathWatchSpec.scala:239`; texto grabado en `rt-death-pact-order` | (a): las demás cargas de AC-SUP-017 pedirían un accesor cada una |
| Q-DW-6 — Responsabilidad del formato de la traza `NoStackTrace` en logs | Decidida por el Owner (2026-11-28, registrada): exclusivamente AC-EVT-017; no condiciona AC-DW-007 (alternativa: mantenerlo también como condición de AC-DW-007) | AC-DW-007 `done`; Q-EVT-8 sigue pendiente en AC-EVT-017 | `DeathWatchSpec.scala:215-245`; `event/Logging.scala:1164-1174` | bajo: sólo texto de log, trazado y no excluido |
| Q-CELL-12 — Receive timeout: marca `NotInfluenceReceiveTimeout` y forma `Option<Duration>` | (a) registro por tipo y (d) `Option<Duration>`, (d) implementada provisionalmente (alternativas de marca: (b) envoltorio; (c) trait con envío propio; de forma: (e) tipo con `Undefined`/`Infinite`/`Finite`; (f) `Duration::MAX` como `Inf`) | Sólo `Identify` no reinicia la espera; `receive_timeout()` no distingue `Inf` de `Undefined` | `Actor.scala:164`; `ReceiveTimeout.scala:36-93`; `ReceiveTimeoutSpec.scala:180-327` | (b) y (c) cambian `receive` o `tell`; (e) cambia dos firmas públicas |
| Q-CELL-13 — Dispatcher que envía el `ReceiveTimeout` | (a), sin implementar: el del actor cuando se pueda elegir dispatcher (alternativas: (b) variante interna ya; (c) aceptar la divergencia) | Ninguna hoy: todo actor del usuario corre en el dispatcher por defecto | `ReceiveTimeout.scala:74-78`; `actor/scheduler.rs` | Quien añada selección de dispatcher debe llevarlo |
| Q-CELL-14 — `InterruptedException` que lanza `dequeue` o `hasMessages` de la cola del usuario en un turno | Sin recomendación; (a) es la conducta actual, anterior a este slice (#452): publicar "Uncaught error from thread" (alternativas: (b) no publicar nada, como el fork-join por defecto; (c) según el executor) | Observado: con el dispatcher por defecto Pekko no publica ese `Error` y Rakka sí; con `thread-pool-executor` Pekko también lo publica. Entrega de mensajes igual en los dos. Con un fork-join de un hilo, tras `dequeue` los mensajes siguientes ven el flag del hilo | `ForkJoinExecutorConfigurator.scala:82-88`; `Mailbox.scala:262-272`; `ActorSystem.scala:877-880`; sonda desechable JDK 17, no grabada | Bajo: sólo una cola del usuario que lance esa excepción. (b) diferiría de Pekko con `thread-pool-executor` |

### Classic: log de fallos de hijos
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-SUP-3 — Causa de una excepción en `Throwable` | (a) `cause: Option<Box<Throwable>>` (alternativas: (b) canal interno junto a `Failed`; (c) aceptar la divergencia) | Hoy el `Error` de un fallo de `preStart`/`postRestart` lleva el texto de la excepción envolvente, no el de la causa | `FaultHandling.scala:406-414`; oráculo: `preStart` publica "init" | (a) cambia un tipo público |
| Q-SUP-4 — `Throwable` con cadenas de causas largas | (a), implementada provisionalmente: `impl Drop` iterativo (alternativas: (b) un tipo propio para `cause`; (c) aceptar el aborto) | Con los campos encapsulados (Q-SUP-7) se leen por accesores; dentro del crate, mover un campo por valor, desestructurarlo por valor o usar `..otro` falla con `E0509`, y un `const Throwable` ya no sirve como patrón (`PartialEq` manual); a cambio, soltar, clonar, comparar e imprimir con `Debug` una cadena larga no aborta el proceso | Sonda desechable JDK 17: `equals` es identidad y `printStackTrace` de 10000 causas lanza `StackOverflowError` capturable | (a) rompe a quien mueva un campo fuera de un `Throwable` |
| Q-SUP-5 — Superclases que `Throwable` conoce sin declararlas | (a), implementada provisionalmente: sólo las clases que el runtime lanza o nombra y las raíces `Throwable`, `Error` y `Exception` (alternativas: (b) tabla de subclases del JDK; (c) tipo público de clase compartido con `makeDecider`) | `Throwable::new("java.lang.AssertionError")` sin `with_superclasses` reinicia (Pekko escala); un `NumberFormatException` sin declarar no es un `IllegalArgumentException`; sin (c) no se puede portar la forma de `makeDecider` con pares `CauseDirective`, que ordena por jerarquía (las formas con lista de clases y `JDecider` no la necesitan) | `FaultHandling.scala:269-300`; que Pekko escala un `AssertionError`: caso grabado `cl-assertion-escalates` (#449) | (a): un usuario que no declare un `Error` lo ve reiniciar en vez de escalar |
| Q-SUP-6 — Errores fatales que Pekko no supervisa | (a), aceptada con cambios por el Owner (2026-11-28): se supervisan los fallos recuperables que puedan capturarse, sin prometer recuperación ante `panic=abort` ni otros irrecuperables; divergencia registrada; Q-MBX-17 sigue propuesta (alternativa: (b) trato propio para `VirtualMachineError`, `ThreadDeath`, `LinkageError`, `ControlThrowable`) | Un `Throwable` declarado como esos escala por la jerarquía de actores; en Pekko llega al manejador de errores fatales de la JVM | `dungeon/FaultHandling.scala:353-359` | Bajo en Rust: no hay equivalente de esos errores salvo que el usuario los declare |
| Q-SUP-7 — Forma pública de la clasificación de `Throwable` | Aceptada con condiciones por el Owner e implementada: `class`, `message`, `cause` y `superclasses` cerrados fuera del crate; constructores `new`, `illegal_state`, `with_cause` y `with_superclasses`; accesores `class()`, `message()`, `cause()` y `superclasses()`, más `is_a` | Fuera del crate no se construye un `Throwable` por literal, no se desestructura y sus campos no se leen ni asignan directamente; `Debug` imprime lo declarado y `PartialEq` lo compara | `actor/fault.rs`; `tests/classic_throwable_api.rs` | Rompe la API antes del primer release |
| Q-SUP-8 — Redeclarar la jerarquía de una clase conocida | (a), implementada: las clases conocidas conservan su jerarquía y lo declarado sobre ellas se ignora; elegida por el Owner y registrada (alternativas: (b) lo declarado gana; (c) la declaración sólo añade) | Una `PostRestartException` declarada bajo `java.lang.Error` sigue siendo una `ActorInitializationException`; quien quiera otra clasificación usa otro nombre de clase | `actor/fault.rs`; `tests/classic_throwable_known_classes.rs` | Con (b) un usuario podría romper la invariante de Q-SUP-1 |
| Q-SUP-9 — Texto de AC-SUP-010 sobre volver a suspender un actor fallado | (a), aceptada por el Owner (2026-11-28): frase corregida según el código (`handleInvokeFailure` suspende siempre; `isFailed` sólo decide el perpetrador); alternativa (b): mantenerla y cambiar la conducta | Con (a) ninguna: Rakka ya sigue el código; con (b) un fallo repetido dejaría de incrementar `suspendCount` y diferiría de Pekko | `dungeon/FaultHandling.scala:214-225` (el comentario de `:57-58` dice lo mismo que la frase) | Bajo: sólo texto del contrato |
| Q-SUP-10 — `PreRestartException.messageOption` en la carga del fallo | (a), implementada provisionalmente: no se conserva (alternativas: (b) accesor `message_option()` fuera de la igualdad; (c) en la igualdad por identidad) | Es dato de la excepción según Q-DW-5 y en Pekko entra en la igualdad: dos `PreRestartException` que difieren sólo en un mensaje de la misma clase son iguales en Rakka y distintas en Pekko; un suscriptor de `Error` no puede leer el mensaje | `Actor.scala:224-236` | (b) retiene valores del usuario dentro de los fallos publicados |
| Q-SUP-11 — Forma pública de los puntos de extensión de `SupervisorStrategy` (AC-SUP-013) | (d), sin implementar: variante `SupervisorStrategy::Custom` con un trait de métodos por defecto que reciben el `ActorContext` (alternativas: (a) métodos en el trait `Actor`; (b) cierres en `OneForOneStrategy`/`AllForOneStrategy`; (c) `SupervisorStrategy` pasa a ser un trait) | Hasta que se responda no hay `sender()` en el decider ni `handleChildTerminated`/`processFailure`/`handleFailure`/`logFailure`/`loggingEnabled` sobrescribibles (`loggingEnabled` sólo es un valor fijo), y no se pueden crear hijos mientras un reinicio espera (AC-CELL-007.2) | `FaultHandling.scala:322-451` (`loggingEnabled`: `:394`); `SupervisorMiscSpec.scala:143-179`; `DeathWatchSpec.scala:215-245` | Con (d) deja de compilar un `match` exhaustivo ajeno sobre el enum y `max_nr_of_retries()`, `decide()` e `is_all_for_one()` quedan sin respuesta definida para `Custom` |
| Q-SUP-12 — Prueba de estrés reducida de AC-SUP-010 | (a), aceptada por el Owner (2026-11-28): evidencia funcional complementaria, no porte 1:1 (alternativas: (b) tratarla como porte 1:1; (c) no aceptarla) | AC-SUP-010 sigue `partial`: el estrés original no está portado 1:1; lo que se conserva y lo que no está en la ficha | `SupervisorHierarchySpec.scala:139-349,426-660,916-941`; `actor/supervision_stress_tests.rs` | Bajo: no cambia conducta ni cierra filas |
| Q-SUP-13 — Parada de emergencia (AC-SUP-016): ¿dependencia necesaria de AC-CELL-021 y se implementa? | Decidida por el Owner el 2026-11-28 (owner-decisions.tsv): AC-SUP-016 se implementa y no es una dependencia semántica necesaria de AC-CELL-021, demostrado por la matriz y la revisión independiente | AC-CELL-021 `done`; AC-SUP-016 sigue `partial` mientras tenga comportamientos pendientes de verificar | `dungeon/FaultHandling.scala:235-244`; `Dispatch.scala:136-147`; `docs/evidence/slices/EmergencyStopProbe.java` (sonda, no caso grabado) | Observado por lectura, sin confirmar: el único disparador conocido en Rakka depende de que `drop_guarded` no guarde el payload que lanza el propio descarte; el mismo hueco en el `throwable_of` de `fail`, fuera de todo catch, aún podría dejar un actor suspendido; arreglar `drop_guarded` haría que el test y los casos dejaran de llegar a la parada de emergencia |
| Q-SUP-14 — Traza de pila del texto de la parada de emergencia | (a), implementada provisionalmente: nada se añade donde Pekko añade la traza de la JVM (alternativas: (b) ` (clase: mensaje)`; (c) `Backtrace` de Rust) | Sólo el texto del `Error` "emergency stop: .." de un fallo que no es NoStackTrace; para NoStackTrace coincide byte a byte | `event/Logging.scala:1165-1174`; caso `es-handling-fails` | bajo: sólo texto de log |
| Q-SUP-15 — Un `Resume` que no se puede enviar deja suspendidos para siempre al hijo y a los siguientes | (a), implementada: la conducta de Pekko (alternativas: (b) avisar a cada hijo por separado; (c) no volver a suspender a los que no recibieron el `Resume`) | Sólo cuando el envío de un `Resume` lanza; el único disparador conocido es patológico | `dungeon/FaultHandling.scala:130-153,214-245`; caso `fp-resume-send-fails` | alto si se diverge: cambia la conducta observable respecto de Pekko |
| Q-SUP-16 — Supervisor sin instancia al procesar un `Failed` | (a), conducta actual: la estrategia por defecto (alternativa: (b) reproducir el NPE de Pekko). Visto sólo en la fuente, sin caso del oráculo | AC-SUP-002 | `dungeon/FaultHandling.scala:305-325` | proposed |
| Q-SUP-17 — `restart_child` y `resume_child` exigen causa | (a), conducta actual: la causa es obligatoria (alternativa: (b) causa opcional, que cambia `pre_restart`/`post_restart`); sin ella no se expresa `resumeChild(child, null)`, que reanuda sin borrar el fallo | AC-SUP-013 | `FaultHandling.scala:434-453` | proposed |
| Q-SUP-18 — Accesores quitados de `SupervisorStrategy` | (a), conducta actual: quedan como campos de las dos estrategias (alternativa: (b) restaurarlos devolviendo `Option`, que no es compatible) | AC-SUP-013, AC-SUP-021 | `supervision.rs` | proposed |
| Q-SUP-19 — Fatales de la JVM no declarados | PROPUESTA (b): escalar como un fatal declarado | hoy `StackOverflowError` sin superclases se reinicia | Pekko no lo supervisa (`ActorCell.scala:542`, `ActorSystem.scala:875-895`) | un actor se reinicia tras un fallo que en Pekko termina la JVM |
| Q-DSP-8 — Qué puede lanzar un executor del usuario cuando se migre el SPI `ExecutorServiceConfigurator` (AC-DSP-010; AC-CELL-007.3, AC-CELL-007.4) | (a), sin decidir: `execute` puede lanzar un `Throwable`, que trata el envío como hoy; un fallo ilegible no se expone (alternativas: (b) además, una forma pública de lanzarlo; (c) `execute` sólo puede rechazar, con exclusión explícita) | Hoy ninguna: el executor es interno y nada produce un fallo ilegible (`MBX-RS-02` pendiente). Con (a) no hay forma prevista de llegar al `Error` "restarting <child>" desde código de usuario, y en Pekko sí; el camino con un hijo muerto aún listado, sólo a través de la fuga de `drop_guarded`, ya se ejecuta con la carga patológica (caso `fp-restart-survivor-send-fails` y `tests/classic_fault_propagation.rs`); queda pendiente sólo el camino del executor (`MBX-RS-02`) | `Dispatcher.scala:146-171`; `dungeon/Dispatch.scala:136-148`; `dungeon/FaultHandling.scala:293-297`; casos `MBX-RS-01/02` de `cases/oracle-only/mailbox.golden` | (b) añade API pública; (c) cambia conducta observable |
| Q-DSP-9 — Rechazo de `registerForExecution` dentro de `MessageDispatcher.resume` (AC-DSP-023; AC-MBX-001) | Sin decidir, sin recomendación: (a) `Dispatcher::resume` publica el `Error` del rechazo y no propaga nada, como `run_mailbox` con la misma llamada; (b) el rechazo se propaga hasta `handleInvokeFailure`, como en Pekko. El caso de oráculo MBX-DS-04 no fue aprobado (D1, 2026-12-09) | Hoy ninguna según la revisión de slice 1: todo llamador de `resume_after_failure` corre dentro de `system_invoke` con el mailbox `Scheduled`, así que nada se envía ni se rechaza; un llamador nuevo fuera de un turno lo haría observable | `AbstractDispatcher.scala:326-332`; `Dispatcher.scala:146-171`; `dungeon/FaultHandling.scala:64`; `ActorCell.scala:490-580` | Mientras siga abierta, AC-DSP-023 y AC-MBX-001 quedan `partial` |
| Q-DSP-10 — Apagados explícitos del sistema al terminar frente a la recreación del executor (AC-DSP-001; AC-DSP-016.1, AC-SCH-009) | Sin decidir: (a) hasta S-B2 los apagados al terminar siguen definitivos y `Dispatcher::shutdown` pasa a ser el reutilizable de Pekko; (b) reutilizables ya en S-B0; (c) fusionar S-B0..S-B2 (supera 400 líneas) | (a): ninguna hoy (una tarea tras terminar sigue rechazada); (b): una tarea tras terminar corre en un pool recreado que nadie apaga hasta S-B2 | Pekko no apaga dispatchers al terminar (`ActorSystem.scala:1093,1193`); los recrea y apaga con `shutdownAction` (`AbstractDispatcher.scala:245-304`); `DispatcherShutdownSpec.scala:32-51` | (b) deja hilos vivos tras terminar; (a) conserva un rechazo que Pekko no tiene hasta S-B2 |
| Q-DSP-11 — Momento de creación del primer executor y error si faltan hilos (AC-DSP-001; AC-SYS-001.2) | Sin decidir: (a) primer executor con el dispatcher (el `ConfigurationException` probado no cambia), siguientes perezosos y un fallo de creación es un rechazo que el siguiente uso reintenta; (b) todo perezoso como Pekko, fallo en el primer uso como rechazo; (c) como (b) con `ConfigurationException` en el primer uso | (a): ninguna hoy; (b)/(c): el error deja de aparecer al crear el sistema o desplegar | `Dispatcher.scala:52-63` (fábrica ansiosa, executor `lazy val`); la falta de hilos en la JVM es `OutOfMemoryError`, sin spec | (b) cambia dos pruebas vigentes (`system_from_config.rs:209`, `deployment.rs:163`) |

### Classic: ActorSystem desde una Config
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-SYS-7 — Forma pública de crear un `ActorSystem` desde una `Config` y de exponer sus `Settings` | (a), aceptada por el Owner (2026-11-28) e implementada: `ActorSystem::create_from_config(name, Config)`, `config_settings() -> Option<&config::Settings>` y `CreateError` (alternativas: (b) todo sistema tiene `Config` y `create(name)` carga la de la aplicación; (c) builder) | La clase y el mensaje de cada rechazo son los de Pekko en las tres; con (a) un sistema creado sin `Config` no expone `config::Settings` y `create(name)` no lee `application.conf` | `ActorSystem.scala:301,846-860,387-491`; `tests/classic_system_from_config.rs` | Cambiar la firma antes del primer release; por esta vía no se puede suministrar un registro de estrategias del guardián del usuario (deuda funcional pendiente) |

### Classic: scheduler
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-SCH-5 — API de `scheduleOnce`, `scheduleWithFixedDelay` y `scheduleAtFixedRate` (esta última añadida el 2026-11-29, AC-SCH-003): tipo del retardo y executor implícito | (a), implementada provisionalmente: `std::time::Duration` y envío en el dispatcher por defecto (alternativas: (b) duración con signo, como `Timeout`; (c) parámetro de executor explícito) | Un retardo negativo no se puede pasar y no se puede elegir el executor del envío (en `scheduleOnce` y en el retardo inicial Pekko trata un negativo como cero; como `delay` de `scheduleWithFixedDelay` lo rechaza con `IllegalArgumentException`, sonda 2.0.0). Un retardo de más de i64::MAX ns (inexpresable en Pekko) se rechaza como demasiado lejano, con los segundos saturados en el texto. En `scheduleAtFixedRate` un intervalo negativo (en Pekko `IllegalArgumentException`) tampoco se puede expresar | `Scheduler.scala:284-306,355-419`; `LightArrayRevolverScheduler.scala:134-170,181-186,223-253` | Bajo: cambiar la firma de `schedule_once` antes del primer release |
| Q-SCH-6 — Rueda del scheduler: `ticks-per-wheel` de 0 o menos | ACEPTADA (a) por el Owner 2026-12-02 (instrucción en la sesión): rechazar `ticks-per-wheel <= 0` al crear el sistema (alternativas: (b) paridad literal; (c) reinicios limitados) | Pekko acepta 0 e Int.MinValue y queda con un scheduler que no ejecuta tareas con retardo positivo y un hilo del timer que falla y se reinicia sin fin (oráculo 2.0.0, SCH-CF-03/04) | `LightArrayRevolverScheduler.scala:57-60,271,308-326,341` | Bajo |
| Q-SCH-7 — Scheduler: `shutdown-timeout` negativo | ACEPTADA (a) por el Owner 2026-12-02 (instrucción en la sesión): rechazar un `shutdown-timeout` negativo al leer la configuración (alternativas: (b) conservarlo como Pekko; (c) recortarlo a cero, descartada) | Pekko lo acepta y `close()` falla con `TimeoutException` (oráculo 2.0.0, SCH-CF-05) | `LightArrayRevolverScheduler.scala:81,181` | Bajo |
| Q-SCH-8 — Carrera entre `cancel()` y la ejecución de un `TaskRunOnClose` en `close()` | PROPUESTA (a), aprobada por el Owner en la sesión del 2026-12-10 y registrada en `docs/decisions/owner-decisions.tsv`: reclamo atómico, cancelar y ejecutar se excluyen (alternativa: (b) la secuencia de Pekko) | Toda tarea aceptada se ejecuta exactamente una vez (SchedulerSpec A2) | `LightArrayRevolverScheduler.scala:188-218,398-430`; carrera derivada del código, no reproducida | Bajo |
| Q-SCH-9 — `close()` acotado por `shutdown-timeout` y su ajuste público | PROPUESTA (a), aprobada por el Owner en la sesión del 2026-12-10 y registrada en `docs/decisions/owner-decisions.tsv`: S-B0'b añade el `close()` acotado y un campo en `system::Settings` sujeto a análisis de compatibilidad; (c) sacar C1 de AC-SCH-009, rechazada | `close()` deja de esperar sin límite al hilo del timer | `LightArrayRevolverScheduler.scala:89,113,188-199` | Medio (API pública) |
| Q-SCH-10 — Clasificación de excepciones de tareas internas en `close()` y en el hilo del timer | PROPUESTA (a), aprobada por el Owner en la sesión del 2026-12-10 y registrada en `docs/decisions/owner-decisions.tsv`, sin implementar: la clasificación de Pekko por camino (alternativas: (b) ignorar `SchedulerException` y seguir; (c) catch-all como divergencia) | `close()` ignora `SchedulerException`, propaga `InterruptedException` y fatales, loguea NonFatal; en el timer, `InterruptedException` re-interrumpe y NonFatal va a `reportFailure` | `LightArrayRevolverScheduler.scala:190-197,403-411`; Rakka captura todo pánico | Medio (AC-SCH-009, AC-SCH-008.3, AC-DSP-001) |
| Q-SCH-11 — Fallo y recuperación del hilo del timer | PROPUESTA (a), aprobada por el Owner en la sesión del 2026-12-10 y registrada en `docs/decisions/owner-decisions.tsv`, sin implementar: la recuperación de Pekko (alternativas: (b) sin reinicio, informar, rechazar tareas nuevas y conservar las `TaskRunOnClose`; (c) comportamiento actual como divergencia) | Hoy el hilo muere sin log, se siguen aceptando tareas y `close()` pierde en silencio las `TaskRunOnClose` pendientes | `LightArrayRevolverScheduler.scala:307-329`; EventStream sin canal Info | Alto (AC-SCH-015, AC-SCH-009, AC-SCH-008.3, AC-DSP-001) |
| Q-SCH-12 — `close()` no despierta al hilo del timer; parada tras la espera | PROPUESTA (a) corregida, aprobada por el Owner en la sesión del 2026-12-11 y registrada en `docs/decisions/owner-decisions.tsv`: sin `unpark()`, `thread::sleep()` en el Waiter de producción, chequeo de parada justo tras la espera (no se ejecuta el bucket pendiente); se retira la premisa de la discovery (Pekko ejecutaría ese bucket) | Paridad de tiempo y de la carrera del timeout de `close()` | `LightArrayRevolverScheduler.scala:118-125,255-265,330-336,364-369` | Medio (apagado) |

### Configuración: redacción de variables de entorno

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-37 — Redacción de una concatenación que contiene una variable de entorno (`prefijo-${SECRETO}`) en `renderWithRedactions` | (b) ocultarla en cualquier orden, como diferencia sólo por seguridad (alternativas: (a) imprimirla completa como Pekko; (c) la conducta de hoy) | Con (a), `Settings.toString` imprime en claro un secreto concatenado con texto; con (b) imprime `<env variable>` donde Pekko imprime el valor | `Helpers.scala:180-194`; Typesafe Config 1.4.9, casos co-0051, co-0053, co-0054 | (a): un secreto acaba en logs; (b) y (c): texto distinto del de Pekko |

Q-CFG-37, registrada en `owner-decisions.tsv` el 2026-11-28. Instrucción del Owner del 2026-11-28, transmitida por el agente coordinador (el agente que implementa no la recibió del Owner): «Mantener la protección de secretos de Rakka. No reproducir la exposición de valores sensibles de Typesafe Config. Autorizo esta diferencia semántica exclusivamente por razones de seguridad. Documentá su alcance exacto y agregá pruebas de regresión, incluyendo interpolaciones parciales como prefix-${SECRET}. El oráculo debe distinguir esta diferencia aprobada de una divergencia inesperada, sin ocultarla ni eliminar silenciosamente el escenario.».

Q-CFG-37, alcance vigente. `render_with_redactions` (y `Settings.toString`) oculta todo valor de texto que salió de una variable de entorno o contiene uno (concatenado delante, detrás, en medio o varios, también a través de otra clave, en objetos y listas y con `${?X}`), y `{:?}` de `Config`, `ConfigValue`, `Settings` y `Deploy` tampoco lo imprime; orígenes y comentarios siguen a Typesafe. `Display` de `Deploy` también lo oculta (Q-CFG-39). Siguen exponiendo el valor: los getters y toda cadena que salió de ellos, los mensajes de error (no usan el render que oculta) y `render_concise`.

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-39 — `Display` de `Deploy` con valores de variables de entorno: ¿debe ocultarlos? | (b) ocultarlos, como diferencia sólo por seguridad (alternativa: (a) imprimirlos como Pekko) | Con (b), `Deploy.toString` imprime `<env variable>` donde Pekko imprime el valor | `Deployer.scala:163`; casos co-0064, co-0065 (diferencia aprobada); co-0066 es el control | (a): un secreto acaba en logs; (b): texto distinto del de Pekko |

Q-CFG-39, registrada en `owner-decisions.tsv` el 2026-11-28. Instrucción del Owner del 2026-11-28, transmitida por el agente coordinador: «Autorizo redactar los secretos en Display de Deploy como diferencia semántica explícita respecto de Pekko por razones de seguridad. Condiciones: Reutilizá el mecanismo de protección de secretos de Config, evitando duplicar lógica. Conservá la procedencia sensible de los valores, incluyendo interpolaciones parciales y anidadas. No ocultes indiscriminadamente valores no sensibles. No modifiques los getters ni los valores efectivos utilizados por los actores. Registrá la decisión en owner-decisions.tsv, con alcance, justificación y evidencia. Incorporá pruebas de regresión mediante TDD. El oráculo debe reconocer exclusivamente esta diferencia aprobada. Cualquier otra divergencia debe seguir fallando.»

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-CFG-38 — Cierre de AC-CFG-017.2 a .5 con AC-CFG-001 `partial`: dependencia semántica específica | (a) «Autorizo aplicar el criterio de dependencias semánticas específicas a AC-CFG-017.2, .3, .4 y .5. No es obligatorio cerrar AC-CFG-001 si ninguna de sus cláusulas pendientes es necesaria para esos contratos. Exijo evidencia individual y revisión independiente antes de marcar cada fila como done.» (Registrada en `owner-decisions.tsv` el 2026-11-28) | Con (a), AC-CFG-017.3 a .5 pasan a `done`; con (b), siguen `partial` | `docs/evidence/config-env-rows.md` | Una cláusula de AC-CFG-001 resulta necesaria y hay que reabrir la fila |

Q-CFG-38, registrada en `owner-decisions.tsv` el 2026-11-28. La última revisión independiente (transmitida por el agente coordinador) concluyó que AC-CFG-017.2, .3, .4 y .5 pueden estar `done`.

## Decisiones del Owner del 2026-11-29 (cierre Classic)

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-25 — Cierre por dependencias semánticas específicas en todo el inventario Classic | Decidida (registrada): (a) | ninguna fila en particular (regla de cierre) | `docs/inventory/actor-classic.tsv (columna depends_on)` | ver owner-decisions.tsv |
| Q-REF-14 — actorOf con nombre null | Decidida (registrada): (a) | AC-REF-009.1 | `actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala` | ver owner-decisions.tsv |
| Q-REF-15 — Envío de un mensaje null | Decidida (registrada): (a) | AC-REF-002 | `actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:43-53` | ver owner-decisions.tsv |
| Q-CELL-15 — Cola de mensajes null en la comprobación del tipo de mailbox | Decidida (registrada): (a) | AC-CELL-026 | `actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:93-100` | ver owner-decisions.tsv |
| Q-UTIL-29 — Aserciones de ask dentro de AC-UTIL-001 | Decidida (registrada): (a) | AC-UTIL-001 | `docs/inventory/contracts/classic-foundation.md (AC-UTIL-001 A1, A2)` | ver owner-decisions.tsv |
| Q-X-26 — Contrato responsable de CMPA-17 y de las cláusulas exclusivamente remotas | Decidida (registrada): identificar primero el contrato responsable; identificación pendiente | AC-PATH-002 ; AC-DW-010 ; AC-DW-012 ; AC-CELL-008.1 ; AC-SYS-011 (lista no exhaustiva) | `docs/inventory/contracts/classic-foundation.md (AC-PATH-002)` | ver owner-decisions.tsv |
| Q-X-27 — Ampliación del cierre por dependencias específicas a dependencias pending y partial | Decidida (registrada): (a) | ninguna fila en particular (regla de cierre) | `docs/inventory/actor-classic.tsv (columna depends_on)` | ver owner-decisions.tsv |
| Q-UTIL-30 — `Timeout.create` con una `java.time.Duration` negativa (respondida: accepted_with_changes) | Decidida: queda `partial` salvo que se demuestren las tres condiciones de null con prueba o firma de la API | Con (b) hay API pública nueva; con (a) los rechazos de `create` negativa no se reproducen | `std::time::Duration` no tiene signo; `create(ofNanos(-Long.MAX_VALUE))` falla en Pekko aunque `Timeout::of` de la misma duración es válido (TO-NEG-CREATE-01, uc-0554) | AC-UTIL-001 sigue abierta |
| Q-PATH-8 — Superficie pública de `ActorPathExtractor` (respondida: accepted_with_changes) | Decidida: superficie pública idiomática que preserve el comportamiento del extractor (publicada: `actor_path_extractor`); AC-PATH-006 sólo se cierra con evidencia completa | Con (a) hay API pública nueva; con (b) no hay forma pública de obtener `(Address, elementos)` y `from_string` devuelve `ActorPath`, da `MalformedURLException` en lugar de `None`, descarta elementos vacíos y separa `name#uid` | `ActorPathExtractor` es público en Pekko (`actor/Address.scala:222`) y la fila es `public`; Rust no tiene extractor público (`docs/evidence/path-numeric-errors.md`) | AC-PATH-006 sigue abierta |
| Q-UTIL-31 — `UnsynchronizedByteArrayInputStream`: cambio del array después de construir el stream y argumentos `null` (proposed) | (a) no aplicable: la propiedad se entrega (move), el stream lee la misma asignación (`from_bytes`) y cambiarla después no compila; (b) un stream sobre memoria mutable compartida; (c) mantener `partial` | Con (a) no hay API nueva y no se puede escribir `arr(0)='z'` tras construir; `new(&[u8])` sigue copiando | `UnsynchronizedByteArrayInputStreamSpec.scala:165-171`; `UnsynchronizedByteArrayInputStream.java:31-32,79,96,127,133,204`; `docs/evidence/slices/classic-s100-cheap-util-022.md` | AC-UTIL-022 y AC-IO-012 siguen abiertas |
| Q-CFG-42 — Tamaños en memoria con exponentes de cientos de millones (proposed) | (a) diferencia aceptada; (b) reproducir la excepción desde un límite propio; (c) mantener `partial` | Con (a), `1e-2147483647 B` da 0 en Rakka y ArithmeticException en Typesafe Config | `docs/evidence/slices/classic-s100-slice7b-int-8.md` | AC-CFG-017.3 `partial` |
| Q-UTIL-32 — Cadenas muy largas de causas enlazadas por otros tipos (proposed) | (b) desmontar también `Arc`, `Box` y `SettingsError`; los tipos del usuario quedan como diferencia aceptada. Alternativas: (a) aceptar toda la diferencia; (c) mantener `partial` | Hoy, con 1 000 000 de eslabones así enlazados, soltar o formatear la cadena aborta el proceso; la JVM no | `PekkoException.scala:17-22,38-43`; `docs/evidence/slices/classic-s100-divergent-2.md` | AC-UTIL-004.1 y AC-UTIL-004.2 `partial` |

### Classic: dead letters suprimidos
| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-EVT-9 — Cómo un mensaje del usuario declara `DeadLetterSuppression` | (a), implementada provisionalmente: registro por tipo y sistema, `EventStream::suppress_dead_letters_of::<M>()` (alternativas: (b) envoltorio; (c) trait con envío propio; (d) registro global) | Pekko marca la clase; aquí un sistema al que no se le declara el tipo publica `DeadLetter`. Declarar `SuppressedDeadLetter` no se rechaza (documentado). Mantiene `partial` AC-REF-016 y AC-MBX-021 | `ActorRef.scala:566-573,688-695`; `DeadLetterSupressionSpec.scala:33,89-93`; caso `sdl-user-marker` | La API pública habría que cambiarla |
| Q-EVT-10 — Texto (`toString`) de un mensaje sin tipo conocido en los logs del runtime | (a) registro por tipo y sistema de como se muestra un mensaje del usuario (alternativas: (b) exigir `Debug` al enviar; (c) texto fijo) | Un mensaje es `Box<dyn Any>` (Q-X-3): fuera de texto, enteros, booleanos y caracteres el runtime no tiene su texto; hoy imprime `<message without text>` | AC-EVT-010 ; AC-EVT-009 | `event/Logging.scala:164-173`; `event/DeadLetterListener.scala:134-164` | bajo: solo texto de log |
| Q-EVT-11 — Propiedades de LogMarker: texto y orden de inserción en lugar de Map[String,Any] | (a) texto con orden de inserción (alternativas: (b) valores tipados; (c) igual que Pekko sólo hasta 4 entradas) | Un valor no texto de una propiedad se muestra como texto; con más de 4 propiedades el orden puede diferir del HashMap de Scala | AC-EVT-015 | Que un log con valores no texto difiera de Pekko |

### Serialización (2026-11-30)

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-SER-7 — null en el SPI de serialización (proposed) | (a) | Alternativas: (a) no aplicable: None sólo en find_serializer_for y () como resultado de NullSerializer; toBinary(null)=null de ByteArraySerializer no se puede expresar, ni null en LongSerializer/IntSerializer, que en Pekko da 8/4 bytes a cero, también en la forma buffer (oráculo se: NULL-long, NULL-long-buffer, NULL-int, NULL-int-buffer); (b) Option en todo el SPI; (c) mantener partial | Serializer.scala:432-460; SerializeSpec.scala:245-250 | AC-SER-002 ; AC-SER-003.1 ; AC-SER-003.2 sigue partial |
| Q-SER-8 — Texto de un objeto arbitrario en 'Non boolean flag: <o>' (proposed) | (a), implementada provisionalmente | Alternativas: (a) mostrar String/i32/i64 y 'an undeclared object' para el resto; (b) mostrar el nombre de clase declarado; (c) exigir Display en los mensajes | PrimitiveSerializers.scala:179-205; oráculo se: WRITE-bool-string | AC-SER-003.4 sigue partial |

## Decisiones del Owner del 2026-11-30 (criterio estricto)

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-28 — Resolución de las siete filas done con reserva (criterio estricto) | Decidida (registrada): (a) | AC-UTIL-006.5 ; AC-UTIL-013 ; AC-CFG-020 ; AC-PATH-016 ; AC-REF-001.3 ; AC-CELL-005 ; AC-SUP-015 | `docs/evidence/type-b-rows.md` | ver owner-decisions.tsv |
| Q-X-29 — Registro de contratos eliminados en Pekko 2.0.0 | Decidida (registrada): (a) | ninguna fila en particular (regla de registro) | `docs/inventory/actor-classic.tsv` | ver owner-decisions.tsv |
| Q-X-30 — Separación entre comportamiento productivo e infraestructura de pruebas (Warning de TestEventListener) | Decidida (registrada): (a) | AC-CELL-004 ; AC-SYS-003.1 ; AC-TK-005.3 | `docs/inventory/contracts/` | ver owner-decisions.tsv |
| Q-SYS-8 — ActorSystem::create(name) lee la configuración de la aplicación y devuelve `Result<ActorSystem, CreateError>` | Decidida (registrada): (a) | AC-CFG-001 ; AC-SYS-001.2 ; `create(name)` lee `application.conf` y cambia su tipo de error; reemplaza sólo esa parte de Q-SYS-7 (a) | `ActorSystem.scala:277-283` | ver owner-decisions.tsv |
| Q-SCH-13 — Reparto de aserciones AC-SCH-009 / AC-DSP-001 | PROPUESTA (a): «run TaskRunOnClose» sólo usa scheduler y driver; AC-SCH-009 podría dejar de depender de AC-DSP-001 sólo si el Owner la acepta; hoy se conserva | Un cierre del scheduler no espera al motor de ejecución | `LightArrayRevolverScheduler.scala:188-209`; `SchedulerSpec.scala:665-686` (actor-tests; Future en `system.dispatcher`, :669); `AbstractDispatcher.scala:247,287` (`shutdownAction` = TaskRunOnClose); Q-DSP-10 | Bajo |
| Q-SCH-14 — AC-SCH-009 = reinicio + clearAll + log.error; log.info y relanzamiento en AC-SCH-015 | PROPUESTA (a) | Tras una excepción del hilo del timer se reinicia el hilo y se liberan las tareas con el scheduler parado | `LightArrayRevolverScheduler.scala:307-329` | Medio |
| Q-DSP-12 — Trait `ExecutionContext` (`execute` + `report_failure`) | PROPUESTA (a): traducción de scala.concurrent.ExecutionContext; sin runtime, pool ni motor nuevos; secuencia AC-DSP-016.1 y AC-DSP-017.1, luego AC-DSP-018 | El dispatcher y `ExecutionContext::parasitic` son dos implementaciones del mismo trait | `AbstractDispatcher.scala:139-142,208-224`; `LightArrayRevolverScheduler.scala:403-411` | Medio |
| Q-CELL-16 — Listas intrusivas de SystemMessage no aplicables | PROPUESTA (a) (E-19): equivale SystemMessage + SystemQueue (Q-MBX-5) | SystemMessageListSpec no se porta; se prueba el orden de drenaje | `SystemMessage.scala:29-197,274` | Bajo |
| Q-UTIL-33 — La JDK emulada es la del oráculo (17) | PROPUESTA (a); 17 es la base actual del oráculo (Q-X-16), no una restricción permanente independiente (Q-X-19 propuesta, Q-UTIL-11) | minimum-runnable -1 resuelve a 1; sin hilos virtuales | `JavaVersion.scala:22-26`; `AbstractDispatcher.scala:410-420`; `ForkJoinExecutorConfigurator.scala:39-45,103`; `VirtualThreadSupport.scala:81` | Bajo |
| Q-EVT-12 — null de EventStream/EventBus no aplicable | PROPUESTA (a) (N-23 y N-25) | Sin null de suscriptor ni clasificador; N-24, `sys == null` (modo funcional, `EventStream.scala:52,97-106`), pendiente de decisión del Owner y no declarado no aplicable | `EventStream.scala:61,72,85`; `EventBus.scala:402-414`; N-23/N-24/N-25 = ids de la campaña T1 externa (`divergences-T1.tsv:24-26`) | Bajo |
| Q-CFG-43 — `.json` y `.properties` como fuentes de `load` | PROPUESTA (a) | load lee `application.json` y `application.properties` además de `.conf`; el parser compartido es diseño propuesto | `ActorSystem.scala:280` (sólo la llamada a `load`); fuentes e internos = Typesafe Config 1.4.9, evidencia pendiente | Medio |

## S-C1t (2026-12-12): Q-SYS-9 decidida, Q-SYS-10 propuesta

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-SYS-9 — whenTerminated cuando la parada del scheduler se interrumpe | Decidida (registrada): (a) | AC-SYS-005.3; ratificada por el Owner el 2026-12-12 (OWNER-SC1T-20261212), integrada por el PR #731 (`9b024214`) | `ActorSystem.scala:1093,1193-1196,1354`; `Promise.resolve` de Scala 2.13.18; golden SCH-RC-02 | Bajo |
| Q-SYS-10 — callback de usuario de `registerOnTermination` que lanza `InterruptedException` | PROPUESTA (a): fallar `whenTerminated` como Pekko, en una slice TDD propia; (b) informar y completar con éxito (conducta actual) | Pekko falla `whenTerminated`; Rakka informa el error y completa con éxito. AC-SYS-006 pasa a `partial` | `ActorSystem.scala:1354`; `actor/termination.rs` `run`. Sólo lectura de fuente: sin caso de oráculo ni test | Medio |

Textos ratificados por el Owner (copia literal de `docs/decisions/owner-decisions.tsv`, fila Q-SYS-9), sólo para S-C1t:

> AUTH-SC1T-01: Reproduce the observable Scala Boxed Exception wrapper, including its fully qualified class, message and original InterruptedException cause, supported by upstream and differential evidence.
>
> AUTH-SC1T-02: Reproduce replacement of an earlier termination outcome by the scheduler interruption, as demonstrated by upstream.
>
> AUTH-SC1T-03: Reopen AC-SYS-005, add A3 and regenerate the inventory externally.
>
> AUTH-SC1T-04: Keep fatal termination behavior unchanged within S-C1t. This is a scope restriction, not acceptance of the existing AC-SYS-015 divergence.

Clasificación:

- **Paridad con upstream:** AUTH-SC1T-01 y 02. AUTH-SC1T-03 es trazabilidad.
- **Adaptación Rust:** Q-CELL-2 (no hay interrupción de hilos; Pekko además re-interrumpe el hilo del dispatcher). El Owner autorizó el 2026-12-12 su extensión a la terminación del scheduler sin cambiar la semántica observable del fallo (fila Q-CELL-2 de `owner-decisions.tsv`).
- **Divergencia autorizada:** ninguna. No están aceptadas la de AC-SYS-015 (fallo fatal; AUTH-SC1T-04 sólo la deja fuera de S-C1t) ni la de Q-SYS-10.

## PR-02a (2026-12-15): Q-MBX-22, identidad de `Envelope`

| Decisión | Recomendada | Consecuencia observable | Evidencia contra Pekko 2.0.0 (⚠ si cambió) | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-MBX-22 — Identidad de referencia de `Envelope` | PROPUESTA (a), autorizada por el Owner el 2026-12-15 como D1: cambiar la API de `Envelope` en lo necesario para conservar una identidad intrínseca (constructor público y representación privada) | La construcción mediante literal y la desestructuración exhaustiva de `Envelope` dejan de compilar fuera del módulo que define `Envelope` | `Stash.scala:177-188,253-281`; `AbstractDispatcher.scala:35-56`; `Mailbox.scala:618-621` | Medio |

Texto del Owner (copia literal): «Decisiones Owner PR-02a: D1 AUTORIZADA; D2 AUTORIZADA; D3 PENDIENTE. Continuemos con el primer RED autorizado.» Alcance de D1: "the necessary Envelope API change to preserve intrinsic envelope identity". D2 queda fuera de esta slice y D3 no se implementa. La fila en `owner-decisions.tsv` la escribe el Owner.

PR-02a P2a-0: esta slice registra la decisión; no incorpora código productivo. P2a-1 incorporará la identidad intrínseca de Envelope. La identidad seguirá incompleta hasta P2b. El traspaso de `RepointableActorRef` (`replace_with`) todavía reconstruye el `Envelope` y pierde la identidad; Pekko pasa el mismo (`RepointableActorRef.scala`, `replaceWith`). Lo corrige P2b, con su propio RED de comportamiento. Hasta integrarlo no se añade ningún consumidor público de la identidad y AC-MBX-016 no cambia de estado.

## STR-001 S0 (2026-12-16): Q-X-35 a Q-X-45, reconciliación estratégica

Ratificadas por el Owner el 2026-12-16 (issue #746, PR #747, candidato `8ae9d2bb80d1ba6a64ff0b48eaea52b675d82d02`). Identificadores verificados libres en todas las ramas de `origin` y en los PR abiertos el 2026-12-16. Las filas de `owner-decisions.tsv` las escribe el Owner; hasta entonces el registro las muestra propuestas. La sustitución de D-PR-1, D-PR-3 y de los hitos, con su correspondencia, está en `docs/platform-ready.md`, sección Sustitución (STR-001, 2026-12-16).

| Decisión | Recomendada | Consecuencia observable | Evidencia | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-35 — Charter estratégico | (a), ratificada | Rakka pasa de port de actores a plataforma; la migración de Pekko sigue en alcance | PR #747 (`vision.md`, `principles.md`) | Alto |
| Q-X-36 — Hitos M0 a M4 | (a), ratificada | Los hitos de `platform-ready.md` pasan a PR-M0 a PR-M5 (históricos) | `docs/platform-ready.md` | Medio |
| Q-X-37 — Cierre transitivo; Typed obligatorio en M1 | (a), ratificada con precisiones | Sustituye D-PR-3; el orden de olas de Q-X-13 deja de ser normativo | ROADMAP Platform Ready §4; Q-X-8 | Alto |
| Q-X-38 — Alcance de M3 | Recomendada (a); el Owner eligió (b) | Todos los módulos de Pekko 2.0.0 entran en M3; amplía Q-X-10 | Q-X-10; D-PR-2 | Alto |
| Q-X-39 — Distribución en M2 | (a), ratificada | Modifica D-PR-6 | ADR-0009 de Syntegrity (Proposed) | Medio |
| Q-X-40 — D-PR-4 y D-PR-15 | (a), ratificada | Referencias a los hitos vigentes | nota de AC-SCH-009 | Bajo |
| Q-X-41 — M0 Certified Baseline | (a), ratificada con precisiones | Sólo se reutiliza la certificación del mismo SHA y árbol; la coincidencia de árbol sola no basta | Q-X-20 | Bajo |
| Q-X-42 — M0.1 = STR-001 a STR-006 | (a), ratificada con precisiones | Diagramas de secuencia, despliegue y evolución a STR-003 | issue #746 | Bajo |
| Q-X-43 — División de #747 | (a), ratificada con precisiones | Cuatro PR de hasta 400 líneas tras S0 (plan corregido abajo); validador parcial en los intermedios y estricto al final | PR #747 | Medio |
| Q-X-44 — Incumplimiento de ejecución en sesión | (a), ratificada | Lo ejecutado en sesión no certifica; recertificación externa | PR #747, sección Evidence | Medio |
| Q-X-45 — Sin ampliar gates en STR-001 | (a), ratificada | `check_bilingual.py` no entra en ningún gate (precisión del Owner abajo) | `tools/gates` | Bajo |

Texto del Owner (copia literal):

> Se ratifican las propuestas Q-X-35 a Q-X-45, sujetas a verificar la disponibilidad de sus identificadores, con las siguientes precisiones obligatorias:
>
> 1. Q-X-37: Typed es obligatorio en M1 y constituye la API principal para Syntegrity. Classic proporciona el kernel necesario, según Q-X-8. Se sustituye el orden Classic-first por el cierre transitivo de dependencias. No se requiere completar Classic antes de comenzar Typed.
> 2. Q-X-38: se elige la opción B. Todos los módulos de Apache Pekko 2.0.0 forman parte del alcance de evaluación y migración de M3. Cada módulo debe inventariarse. Las adaptaciones, sustituciones y exclusiones requieren evidencia y autorización del Owner. No se exige reproducir mecanismos específicos de JVM cuando exista una adaptación Rust autorizada.
> 3. Q-X-41: Reutilizar certificaciones existentes cuando correspondan al SHA y árbol exactos y satisfagan la política vigente. No repetir certificaciones innecesariamente.
> 4. Q-X-42: M0.1 comprende STR-001 a STR-006. Los diagramas adicionales de secuencia, despliegue y evolución se transfieren explícitamente a STR-003. Actualizar los criterios de aceptación de STR-001 para reflejar esa transferencia, sin perder trazabilidad.
> 5. Q-X-43: Preservar el candidato 8ae9d2bb y su rama. Dividir #747 según el plan propuesto, con máximo 400 líneas por PR. Verificar que cada candidato intermedio sea autónomo y certificable. Corregir cualquier dependencia circular entre el validador, los documentos, los modelos y sus fixtures. No permitir PRs intermedios que fallen por ausencia de entregables de slices posteriores.
> 6. Q-X-44 y Q-X-45: Registrar el incumplimiento de ejecución determinista dentro de sesión. RED, GREEN, gates y certificación fuera de las sesiones IA. No ampliar infraestructura de gates en STR-001.
>
> Principios estratégicos: Pekko First. Rust Native. Syntegrity First como prioridad de entrega. Tokio como candidato de infraestructura async sujeto a ADX-001. Temporal como referencia arquitectónica de ejecución durable. Agentic Native como evolución de plataforma. Mantener documentación EN/ES equivalente. Archify es una herramienta documental, no un proyecto independiente.

Precisiones del Owner al autorizar la certificación externa de S0 (2026-12-16, copia literal):

> Precisar Q-X-43: El validador puede admitir inicialización parcial durante los slices intermedios. La validación final de STR-001 debe exigir la existencia de ambos árboles documentales y los modelos obligatorios. Eliminar ambos árboles no puede producir PASS en modo estricto. Registrar los tests negativos correspondientes para PR-1, sin implementarlos todavía.
>
> Precisar Q-X-41: No reutilizar automáticamente una certificación por coincidencia de árbol. Respetar la identidad y las reglas de reutilización autorizadas por la política vigente.

Precisión de Q-X-45: propuesta por Architect y **aceptada** por el Owner (2026-12-16), registrada en `owner-decisions.tsv`. Motivo: en `b56c902d` el gate `python-tests` falló en `test_every_test_file_of_the_suites_runs`, porque `tools/architecture/tests` no estaba registrado. Texto aceptado:

> Precisión del Owner (2026-12-16): «Q-X-45 prohíbe agregar gates, niveles, runners o infraestructura nueva, y ejecutar check_bilingual.py contra la documentación dentro de un gate. No prohíbe registrar tools/architecture/tests en la tupla SUITES de tools/gates/python_tests.py, el gate python-tests existente, para conservar el invariante de completitud de suites (test_every_test_file_of_the_suites_runs). Sin exclusiones.»

### Plan de división de #747 (Q-X-43), corregido

Dependencia circular encontrada en `8ae9d2bb`: `check()` de `tools/architecture/check_bilingual.py` falla con "Missing or unmatched pairs" si `docs/en|es` o `docs/shared/architecture/models/en|es` no tienen archivos, y `documentation.md` describe el validador, el lock y ARC-002. Con ese código ningún orden de los cuatro PR deja pasar al validador en los intermedios. Corrección (en PR-1, con su propio RED externo): un árbol bilingüe que no existe en ningún idioma no tiene nada que comparar; un árbol presente sin archivos o con pares desparejados sigue fallando. Esa admisión es sólo del modo parcial (por defecto, PR-1 a PR-3); `check_bilingual.py --strict` (validación final de STR-001, PR-4) exige `docs/en` y `docs/es` con archivos y los modelos obligatorios `arc-001.json` y `arc-002.json` en `docs/shared/architecture/models/en` y `es`, y además, en `docs/en` y `docs/es`, `vision/vision.md` y `architecture/{principles,documentation,migration}.md`. Los fixtures de los tests ya son autónomos (repositorios temporales con su propio `register.tsv`).

| PR | Rama | Contenido | Líneas | Requiere |
|---|---|---|---|---|
| PR-1 | `chore/str-001-validator` | Commit RED: tests de `8ae9d2bb` (sin los de identificador duplicado y extremo desconocido, salvo que la sonda demuestre cobertura) y la comprobación de topología de `97aea270`. Commit GREEN: `check_bilingual.py` de `8ae9d2bb` reducido según Q-X-46. Después RED y GREEN de la corrección de árboles ausentes y del modo `--strict`, con los tests negativos N-1 a N-9 | ≤340 | Sonda de Archify (Q-X-46) |
| PR-2 | `chore/str-001-archify-arc-001` | Sólo datos (sin código ni RED/GREEN): `.gitignore`, `tools/architecture/archify.sha256` con el archivo y las salidas de ARC-001, `arc-001.json` EN y ES | ~195 | PR-1 |
| PR-3 | `chore/str-001-arc-002` | `arc-002.json` EN y ES y sus dos líneas de `archify.sha256` | ~384 | PR-2 |
| PR-4 | `chore/str-001-charter` | `vision`, `principles`, `documentation`, `migration` EN y ES; tabla de hitos según Q-X-36, sección de conflicto sustituida por la referencia a Q-X-36 a Q-X-38, principios según la ratificación, DOC-06 según Q-X-42 | ~260 | S0, PR-1, PR-3 |

Cada rama sale de `origin/feat/pekko-rust-pilot-migration` después de integrar la anterior. En cada SHA intermedio pasan los tests de `tools/architecture`, `check_bilingual.py`, los comandos de Archify de Q-X-46 (desde PR-2) y `tools/package/check.py`. Los hashes de salida de `archify.sha256` salen de la corrida externa de cada PR; los de `8ae9d2bb` se obtuvieron en sesión (Q-X-44) y no son evidencia. La rama `docs/str-001-strategic-charter` y el candidato `8ae9d2bb` se conservan; #747 queda abierto como referencia y lo cierra el Owner.

Tests negativos de PR-1 (registrados; se implementan en PR-1 con RED externo, no antes). Cada uno usa un repositorio temporal propio:

| ID | Estado del repositorio | Modo | Esperado |
|---|---|---|---|
| N-1 | Sin `docs/en`, `docs/es` ni `docs/shared/architecture/models/en` y `es` (ambos árboles eliminados) | `--strict` | exit ≠ 0; nombra los árboles ausentes |
| N-2 | Árboles documentales completos; sin modelos en ningún idioma | `--strict` | exit ≠ 0; nombra los modelos obligatorios ausentes |
| N-3 | Todo completo salvo `arc-002.json` en `es` | `--strict` | exit ≠ 0; nombra `arc-002.json` (`es`) |
| N-4 | `docs/en` con archivos y `docs/es` ausente | parcial y `--strict` | exit ≠ 0 en ambos modos (par desparejado) |
| N-5 | `docs/en` y `docs/es` presentes y vacíos | parcial y `--strict` | exit ≠ 0 en ambos modos |
| N-6 | Todo completo salvo `vision/vision.md` en ambos idiomas | `--strict` | exit ≠ 0; nombra el par ausente |
| N-7 | Todo completo salvo `architecture/principles.md` en ambos idiomas | `--strict` | exit ≠ 0; nombra el par ausente |
| N-8 | Todo completo salvo `architecture/documentation.md` en ambos idiomas | `--strict` | exit ≠ 0; nombra el par ausente |
| N-9 | Todo completo salvo `architecture/migration.md` en ambos idiomas | `--strict` | exit ≠ 0; nombra el par ausente |

### Criterios de aceptación de STR-001 (Q-X-42)

| ID | Criterio | Slice |
|---|---|---|
| CA-1 | Ratificación de Q-X-35 a Q-X-46 y filas del Owner en `owner-decisions.tsv` | S0 |
| CA-2 | Texto de D-PR y de los hitos conservado literal; sustitución trazable | S0 |
| CA-3 | `tools/package/check.py` en verde externo, con el submódulo inicializado | S0, PR-1 a PR-4 |
| CA-4 | RED externo observado y después GREEN externo | PR-1 |
| CA-5 | `check_bilingual.py` con exit 0 en la punta (modo parcial); en PR-4 además `--strict` con exit 0; N-1 a N-9 en verde | PR-1 a PR-4 |
| CA-6 | `shasum -a 256` de las páginas generadas sin diferencias con `archify.sha256`; versión de Node registrada | PR-2, PR-3 |
| CA-7 | `archify browser-check` y revisión visual | PR-2, PR-3 |
| CA-8 | Auditoría de Archify: versión y commit de la etiqueta, licencia, NOTICE, procedencia (Q-X-18), SHA del archivo, sin chequeo de actualizaciones | PR-2 |
| CA-9 | Equivalencia semántica EN/ES con revisión independiente | PR-2 a PR-4 |
| CA-10 | Hitos y etiquetas M según Q-X-36 y Q-X-37 | PR-2, PR-4 |
| CA-11 | Módulos de ARC-002 reverificados contra la base del PR | PR-3 |
| CA-12 | `git status --porcelain` vacío después de generar | PR-2, PR-3 |
| CA-13 | Ningún gate ejecuta el validador contra la documentación; sus tests corren en el gate existente `python-tests` (Q-X-45, con la precisión del Owner) | PR-1 |
| CA-14 | Hasta 400 líneas por PR, sin excepciones; el árbol final difiere de `8ae9d2bb` sólo en lo ratificado | PR-1 a PR-4 |
| CA-15 | Revisión independiente registrada; gate dentro del presupuesto (Q-X-33) | S0, PR-1 a PR-4 |
| CA-16 | Diagramas de secuencia, despliegue y evolución | **Transferido a STR-003** (Q-X-42); deja de ser criterio de STR-001 |
| CA-17 | Q-X-46: única herramienta nueva `check_bilingual.py` y sus tests; ninguna comprobación retirada sin cobertura equivalente; Archify verificado antes de ejecutarse; `SHA256SUMS` cubre parches y `COMMANDS.md` | S0, PR-1 a PR-4 |

### Incumplimiento registrado (Q-X-44)

Durante la preparación de `8ae9d2bb` la sesión del agente ejecutó en su propio entorno el RED de los tests (validador: 12 de 15 contra la comprobación de topología; generador: 4 de 4 contra un stub; identificadores D-PR y ADR/DEV/PROD), el GREEN (21 de 21), `check_bilingual.py` y `generate.py` con Node 26.13.1. Eso contradice la política del Owner del 2026-12-08: toda ejecución determinista, incluido el TDD, va fuera de las sesiones IA. El PR lo declaró como "in-session feedback, not certification"; `tools/package/check.py` no llegó a ejecutarse. Efecto: `8ae9d2bb` no tiene certificación y esos resultados no se citan como evidencia.

Recertificación: sobre los SHA de PR-1 a PR-4, nunca sobre `8ae9d2bb`. El Owner ejecuta fuera de las sesiones, en un checkout limpio: en el commit RED, `python3.12 -I -m unittest discover -s tools/architecture/tests` con exit distinto de 0 y los tests que fallan por la razón esperada; en el commit GREEN, el mismo comando y `check_bilingual.py`; desde PR-2, los comandos de Archify de Q-X-46; y `tools/certify/gate_pr.py` sobre el SHA publicado, con `git status --porcelain` vacío. La evidencia registra SHA, árbol limpio, comando, exit, duración, `python3.12 -V`, `node -v`, SHA-256 de `archify.zip` y configuración del gate (Q-X-20). Una certificación sólo vale para su SHA y su árbol: la coincidencia de árbol sola no reutiliza la de otro SHA (Q-X-41); dentro del gate rige la reutilización de Q-X-20.

## Q-X-46 (2026-12-16): minimalismo operativo, ratificada

Ratificada por el Owner el 2026-12-16 con precisiones; su texto literal es la fila Q-X-46 de `owner-decisions.tsv`, que escribe el Owner. Identificador verificado libre ese día en las 1201 referencias de `origin` y locales. Principios: en `classic-foundation.decisions.tsv`, fila Q-X-46.

- **Única herramienta nueva:** `tools/architecture/check_bilingual.py` y sus tests, excepción Python que no es precedente.
- **Se eliminan del plan:** `generate.py`, `test_generate.py`, `archify.lock.json` (lo sustituye `archify.sha256`) y `certify-s0.sh`. Se usan el CLI de Archify, `gh`, `shasum`, `unzip`, `node`, `git` y `tools/certify/gate_pr.py`. `SHA256SUMS` sigue verificando los parches del Owner e incluye `COMMANDS.md`.
- **Comprobaciones que conserva el validador** (equivalencia estructural EN/ES e integridad documental): pares presentes (parcial y `--strict`, N-1 a N-9), identificadores, estructura, enlaces idénticos, modelos iguales salvo texto traducido, y `locale` y `output` de cada modelo (los campos que la comparación excluye).
- Identificador duplicado y extremo desconocido se retiran sólo si la sonda externa previa a PR-1 muestra que `archify deliver` los rechaza. Enlaces rotos, decisiones conocidas e identificador en el título se conservan: ninguna herramienta existente los cubre y no se crea otro validador.
- El texto literal de las precisiones del Owner tras la revisión de `f70217a6` está en `owner-decisions.tsv` (Q-X-35, Q-X-37, Q-X-38, Q-X-43 y Q-X-46).
- **PR-4:** DOC-04 y DOC-05 de `documentation.md` EN y ES citan `archify.sha256` y estos comandos en lugar del lock y de `generate.py`.

Comandos de Archify (PR-2 y PR-3; desde la raíz del repositorio, con la extracción en un directorio temporal nuevo). `archify.sha256` tiene una línea `<sha>  archify.zip` (`9bd02384334090925b39bd08475b08853969c123bd8d120e85eefcc11c903277`) y una por página generada:

```sh
(
set -euo pipefail
export LC_ALL=C
[ "$(gh api repos/tt-a1i/archify/commits/v3.3.5 -q .sha)" = 9045d28304f325409b5170198633bb653fc203b9 ]
[ "$(gh api 'repos/tt-a1i/archify/contents/LICENSE?ref=v3.3.5' -q .sha)" = d645695673349e3947e8e5ae42332d0ac3164cd7 ]
D=$(mktemp -d)
gh release download v3.3.5 -R tt-a1i/archify -p archify.zip -D "$D"
[ "$(shasum -a 256 "$D/archify.zip" | cut -d' ' -f1)" = 9bd02384334090925b39bd08475b08853969c123bd8d120e85eefcc11c903277 ]
grep -qx '9bd02384334090925b39bd08475b08853969c123bd8d120e85eefcc11c903277  archify.zip' tools/architecture/archify.sha256
unzip -q "$D/archify.zip" -d "$D"
rm -rf docs/shared/architecture/generated
mkdir -p docs/shared/architecture/generated/en docs/shared/architecture/generated/es
for m in docs/shared/architecture/models/*/*.json; do
  o=${m/models/generated}
  ARCHIFY_UPDATE_CHECK_DISABLED=1 node "$D/archify/bin/archify.mjs" deliver architecture "$m" "${o%.json}.html" --repo-root . --no-update-notice
done
node -v
shasum -a 256 docs/shared/architecture/generated/*/*.html | sort -k 2 > "$D/actual"
cat "$D/actual"
grep '  docs/shared/architecture/generated/' tools/architecture/archify.sha256 | sort -k 2 | diff - "$D/actual"
)
echo "exit=$?"
```

La primera vez, sin líneas de páginas en `archify.sha256`, termina con error después de imprimir los hashes que hay que copiar. Tras un cambio intencionado de modelo, el Owner sustituye las líneas de páginas por los hashes impresos en el mismo PR.

## STR-002 (2026-12-17): Q-X-47, arquitectura de ejecución conectable

Ratificada por el Owner el 2026-12-17 (issue #753). Identificador verificado libre ese día en las ramas locales y de `origin`. La fila de `owner-decisions.tsv` la escribe el Owner; hasta entonces el registro la muestra propuesta. Análisis y contrato de aceptación: `docs/en|es/architecture/execution.md`.

| Decisión | Recomendada | Consecuencia observable | Evidencia | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-47 — Executors conectables | (a), ratificada | Ninguna hoy: sólo documentación | `execution.md`; `dispatch/dispatcher.rs:20` | Medio |

Fila propuesta para el Owner (campos separados por tabuladores: `id`, `status`, `decided_on`, `decided_by`, `decision`):

    Q-X-47	accepted	2026-12-17	Owner (instrucción en la sesión)	Se ratifica (a). Rakka conserva la semántica de ejecución de actores; los executors intercambiables aportan el mecanismo. Se mantiene el executor nativo; Tokio u otros podrán incorporarse después sin cambiar los contratos de actor de los consumidores ni bloquear M1. Selección por configuración o inyección al construir; sin reemplazo en caliente. Ver issue #753.

## DOC-000.S0 (2026-12-17): Q-X-48 a Q-X-54, arquitectura documental

Plan: `odd/tasks/doc-000-s0-inventory.md` (PR #754). El Owner resolvió D1 a D7 en la sesión del 2026-12-17. Las filas de `owner-decisions.tsv` las escribe el Owner; hasta entonces quedan propuestas. Identificadores sobre el máximo (Q-X-47) visto en las referencias locales y de `origin` ese día.

Texto literal de la resolución:

- **Q-X-48 (D1):** «ACCEPTED — engineering/ for active engineering records.»
- **Q-X-49 (D2):** «ACCEPTED WITH CONSTRAINT — preserve relative paths during relocation. This is a migration strategy, not a permanent endorsement of the current internal organization.»
- **Q-X-50 (D3):** «ACCEPTED — engineering/legal/, preserving content, provenance and strict cleanroom validation.»
- **Q-X-51 (D4):** «ACCEPTED — platform-ready documentation belongs in the official bilingual documentation. Reconcile superseded content with accepted STR-001 decisions; do not silently restore obsolete decisions.»
- **Q-X-52 (D5):** «NOT APPROVED — no exception to the 400-line limit at this stage. Analyze incremental alternatives for S7. Distinguish pure renames, mechanical reference updates, deterministic generated output and tooling modifications. If an atomic exception is unavoidable, return evidence and request separate Owner authorization.»
- **Q-X-53 (D6):** «ACCEPTED — engineering/evidence/pilot/, preserving evidence and updating AGENTS.md through the existing Owner-controlled process.»
- **Q-X-54 (D7):** «ACCEPTED — record the decisions through the existing formal decision mechanism.»

Filas para `docs/decisions/owner-decisions.tsv` (columnas `id`, `status`, `decided_on`, `decided_by`, `decision`, separadas por tabulador):

```text
Q-X-48	accepted	2026-12-17	Owner (instrucción en la sesión)	ACCEPTED — engineering/ for active engineering records.
Q-X-49	accepted_with_changes	2026-12-17	Owner (instrucción en la sesión)	ACCEPTED WITH CONSTRAINT — preserve relative paths during relocation. This is a migration strategy, not a permanent endorsement of the current internal organization.
Q-X-50	accepted	2026-12-17	Owner (instrucción en la sesión)	ACCEPTED — engineering/legal/, preserving content, provenance and strict cleanroom validation.
Q-X-51	accepted_with_changes	2026-12-17	Owner (instrucción en la sesión)	ACCEPTED — platform-ready documentation belongs in the official bilingual documentation. Reconcile superseded content with accepted STR-001 decisions; do not silently restore obsolete decisions.
Q-X-52	rejected	2026-12-17	Owner (instrucción en la sesión)	NOT APPROVED — no exception to the 400-line limit at this stage. Analyze incremental alternatives for S7. Distinguish pure renames, mechanical reference updates, deterministic generated output and tooling modifications. If an atomic exception is unavoidable, return evidence and request separate Owner authorization.
Q-X-53	accepted	2026-12-17	Owner (instrucción en la sesión)	ACCEPTED — engineering/evidence/pilot/, preserving evidence and updating AGENTS.md through the existing Owner-controlled process.
Q-X-54	accepted	2026-12-17	Owner (instrucción en la sesión)	ACCEPTED — record the decisions through the existing formal decision mechanism.
```

## Q-X-55 y Q-X-56 (2026-12-17): certificación integral posterior al merge y movimientos R100

Consolidación normativa previa a DOC-000.S3. Las filas de `owner-decisions.tsv` las escribe el Owner; hasta entonces quedan propuestas. Identificadores sobre el máximo (Q-X-54) visto en las referencias locales y de `origin` ese día. La corrección del Owner del mismo día retira del primer borrador la autorización de merge por SHA y el squash como método universal: las reglas de merge existentes y sus métodos no cambian.

Texto literal del Owner:

- **Q-X-55:** «Q-X-55 debe establecer que una certificación integral post-merge puede omitirse exclusivamente cuando: la certificación integral pre-merge es APPROVED; la revisión independiente está aprobada; el candidato autorizado no cambió; la base certificada no cambió; el árbol integrado es idéntico al certificado; los submódulos son idénticos; la identidad del commit integrado y sus padres se verifican contra el método de merge; el HEAD remoto y la trazabilidad de evidencias están verificados; los controles dependientes del SHA, historial o entorno están satisfechos; no existe un incidente de reproducibilidad relevante sin resolver que invalide la equivalencia. Si el árbol o la base difieren, o la evidencia es insuficiente, la certificación integral es obligatoria. No dejarlo como evaluación discrecional. Preservar Q-X-41. La equivalencia de árbol no convierte automáticamente el nuevo SHA en un baseline de hito certificado.»
- **Q-X-55 (instrucción original, vigente):** «Mandatory pre-merge certification remains unchanged. No validation may be weakened or removed from the pre-merge gate. Interrupted certifications must not be reported as APPROVED.»
- **Q-X-56:** «Registrar también la decisión R100 ratificada por el Owner: movimientos puros con blob y modo idénticos contabilizan cero líneas efectivas. Mantener el límite de 400 líneas y los reportes raw y rename-aware.»

Filas para `docs/decisions/owner-decisions.tsv` (columnas `id`, `status`, `decided_on`, `decided_by`, `decision`, separadas por tabulador; la fecha de la ratificación de Q-X-56 no consta en la instrucción, se usa la de hoy):

```text
Q-X-55	accepted	2026-12-17	Owner (instrucción en la sesión)	Se ratifica (a). La certificación integral posterior al merge puede omitirse exclusivamente cuando se cumplen todas estas condiciones: certificación integral pre-merge APPROVED; revisión independiente aprobada; candidato autorizado sin cambios; base certificada sin cambios; árbol integrado idéntico al certificado; submódulos idénticos; identidad del commit integrado y de sus padres verificada contra el método de merge; HEAD remoto y trazabilidad de evidencias verificados; controles dependientes del SHA, del historial o del entorno satisfechos; sin incidente de reproducibilidad relevante sin resolver que invalide la equivalencia. Si el árbol o la base difieren, o la evidencia es insuficiente, la certificación integral es obligatoria. No se modifican la autorización de merges ni sus métodos. La certificación pre-merge no cambia y no se debilita ninguna de sus validaciones. La equivalencia de árbol no convierte el nuevo SHA en baseline de hito certificado (Q-X-41). Una certificación interrumpida no se informa como APPROVED.
Q-X-56	accepted	2026-12-17	Owner (instrucción en la sesión)	Se ratifica (a). Los movimientos puros con blob y modo idénticos (R100) cuentan cero líneas efectivas. Se mantiene el límite de 400 líneas y se informan los conteos raw y rename-aware.
```
## STR-004.A (2026-12-17): Q-X-57, persistencia independiente del almacenamiento

Propuesta, sin decidir. Identificador verificado libre el 2026-12-17 en las ramas locales y de `origin`; Q-X-55 y Q-X-56 ya están ratificados (#758) y no se solapan con Q-X-57. Sólo el Owner escribe la fila de `owner-decisions.tsv`. El paquete se regeneró fuera de la sesión con `generate.py`, de modo que `docs/decisions/register.tsv` y `docs/decisions.md` ya registran Q-X-57 con estado `proposed`; eso es registro, no ratificación: la decisión sigue sin resolver hasta que el Owner escriba su fila en `owner-decisions.tsv`. Análisis y contratos de Pekko 2.0.0: `docs/en|es/architecture/persistence.md`.

| Decisión | Recomendada | Consecuencia observable | Evidencia | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-57 — Persistencia independiente del almacenamiento | (a) | Ninguna hoy: sólo documentación | `persistence.md`; `AsyncWriteJournal.scala:443-520` | Medio |

Alternativas: (a) Journal, Snapshot Store, Persistence Query y Durable State de Pekko 2.0.0 como contratos separados de los que dependen kernel y dominio, proveedores como adaptadores conformes elegidos por configuración, reemplazo transparente sólo con garantías iguales, migración y transacciones fuera de los contratos; (b) ligar la persistencia a un motor concreto; (c) no fijar principio hasta abrir STR-004 completo. Ninguna autoriza implementación.

## STR-003 (2026-12-18): Q-X-58 a Q-X-62 y Q-MBX-24, modelo nativo de fallos y supervisión

Respondidas por el Owner el 2026-12-18. Dirección: «Approve ADR-0002 architectural direction: Pekko First — Rust Native.» El texto literal de cada respuesta está en su fila de `owner-decisions.tsv`, registrada en su representación por su instrucción «Proceed with the Owner decision records and ADR documentation preparation.» Límites: «No production implementation yet. No automatic merge. No post-merge certification.» Análisis: `docs/en|es/adr/0002-native-failure-model.md`; el plan, `docs/en|es/architecture/failure-migration.md`, llega en el segundo PR, obligatorio, inmediato al primero y previo a todo slice de implementación.

| Decisión | Respuesta | Consecuencia observable | Evidencia | Riesgo si resulta mal |
|---|---|---|---|---|
| Q-X-58 — Canal de los fallos recuperables | (a) | Cambia la firma de `Actor`; la supervisión no cambia | `props.rs:54-142`; `cell.rs:885-958` | Alto |
| Q-X-59 — `Failure` y `FailureKind` | (a) | Los errores del usuario entran con `?`; los deciders comparan tipos; `PreRestart` conserva el tipo del mensaje, no el mensaje | Prototipo de sólo compilación, anterior a ese campo; ocho grabaciones | Alto |
| Q-X-60 — Directiva por defecto de un panic | (b), Restart; descartada (a), Escalate | Ninguna: se conserva la conducta actual. Con (a), un panic en un actor de nivel superior terminaría el sistema | `classic_throwable_classification.rs:133`, `:156` | Alto |
| Q-X-61 — `Throwable` interno y vista JVM del arnés | (a) | `Throwable` deja la API pública al eliminarse el trait antiguo, no antes; quien active la feature explícitamente ve la vista, sin soporte; `cargo llvm-cov` sin verificar; autoriza una feature y una dev-dependency en `Cargo.toml` | Prototipo, control n8 | Medio |
| Q-X-62 — Transición y criterio de salida | (a) | Dos traits hasta NF-20, que cierra antes del primer slice de supervisión de Typed, de M1 o de un release, lo que ocurra primero | `failure-migration.md` | Medio |
| Q-MBX-24 — Stash con errores tipados | (a) | `stash()` devuelve `Result`; apartar sin mensaje actual es un error y no un nulo | `Stash.scala:181-186`, `:244-251` | Bajo |

Efecto en decisiones previas, sin reinterpretarlas:

| Decisión | Efecto |
|---|---|
| Q-MBX-23 (registro original en `34b29082`) | Registrada aquí: (a) sustituida por Q-MBX-24; (b), el texto del envelope, vigente |
| Q-SUP-7 | Sustituida en parte por Q-X-59 y Q-X-61: los constructores y accesores públicos pasan a `Failure`; siguen las invariantes, las cadenas de causas y los tests desde fuera del crate |
| Q-SUP-1 | Sustituida en parte por Q-X-59 y Q-X-61: `Throwable` y las jerarquías declaradas dejan de ser el modelo de una aplicación; siguen la clasificación y sus directivas |
| Q-DW-5 | Sustituida en parte por Q-X-59: la carga pasa de `Throwable` a `FailureKind`; siguen los datos `dead` y fallo original |
| Q-SUP-4, Q-SUP-5, Q-SUP-19; Q-SUP-10 | Siguen propuestas. Las tres primeras sólo conciernen a la vista JVM interna; Q-SUP-10 (conservar el mensaje completo) también al modelo nativo, que conserva sólo su tipo |
| Q-T-CTX-3, Q-T-SUP-1 | Siguen propuestas; este modelo es un precedente |

## STR-003, segunda parte (2026-12-18): Q-X-63 a Q-X-67, Q-SUP-20, Q-SUP-21, Q-SCH-15, Q-SCH-16 y Q-MBX-23

Instrucción del Owner: «The objective is to eliminate JVM exception semantics from Rakka's native implementation, not to rename Throwable to Failure.» El texto literal de cada respuesta está en su fila de `owner-decisions.tsv`, que escribe el Owner; ninguna autoriza implementación. Inventario: `docs/inventory/native-failure-inventory.tsv`.

- **Q-X-63 (a), Q-X-64 (a):** `Throwable` desaparece del build por defecto y los textos de Pekko los escribe el arnés, sin `__jvm-compat`. El modelo sobre las grabaciones es diagnóstico: la compatibilidad se declara con el replay del runtime en Rust.
- **Q-X-65 (a):** sin variante para la interrupción, sólo en las 18 grabaciones de abajo.
- **Q-X-66 (a), Q-X-67 (a):** los nombres Java de once errores de dominio se limpian antes del primer release, sin bloquear M1; 35 slices son una línea base y no un compromiso.
- **Q-SUP-20 (b):** `Failure::unrecoverable` escala por defecto. Ninguna divergencia; con (a) o (c), `cl-error-through-user`, `gs-default-error-ends` y `gs-stop-error-escalates` dejarían el sistema en marcha. Riesgo alto.
- **Q-SUP-21 (a):** `isFatal`, `isNonFatal` y `sneakyThrow` no tienen forma nativa; AC-JAPI-005.3 conserva sus 78 veredictos.
- **Q-SCH-15 (b):** conserva `SCH-RC-02`: una tarea ejecutada de tres, ningún error informado y la terminación falla con la causa. Con (a) serían tres, tres y terminación normal. Excepción acotada al criterio 10 del plan: `CloseError::Stopped` no tiene productor hasta S-B1. Riesgo medio.
- **Q-SCH-16 (a):** se elimina la lista de clases fatales, sin productor ni grabación. Sólo condiciona NF-13. Riesgo bajo.
- **Q-MBX-23:** (a) sustituida por Q-MBX-24; (b) vigente.

Q-X-65, texto: en `ie-receive-restart`, `ie-receive-resume`, `ie-receive-twice`, `ie-no-message`, `ie-subclass`, `ie-child-suspended`, `ie-escalated`, `ie-decider`, `ie-pre-restart`, `ie-post-restart`, `ie-post-stop`, `ie-constructor-stop`, `ie-ctor-actor`, `ie-prestart-actor`, `ie-prestart-stop` y `mb-0042` la interrupción sólo cambia nombres o frases, y se conservan directivas, orden, suspensión y limpieza. No aplicables: `ie-create-restart` e `ie-create-resume`, donde una creación interrumpida no se repite; sin interrupción Pekko la repite (`cf-prestart-restart-ok`).

Ninguna de estas decisiones bloquea NF-1 ni NF-2. Q-MBX-17 debe responderse antes de NF-15.

**Enmienda de alcance, Q-X-68 (a), 2026-12-18:** la iniciativa de Q-X-66 cubre todos los errores de dominio verificados con nombres Java, 25 tipos y no once. Su hito, antes del primer release, y que no bloquea M1 no cambian. La lista está en `docs/es/architecture/failure-migration.md`.

## STR-003, ejecución (2026-12-18): Q-X-69 y Q-X-70

Instrucción del Owner: «Owner approves alternative 1: one coordinated native failure refactoring initiative.» El texto literal está en las filas de `owner-decisions.tsv`.

- **Q-X-69 (a):** excepción al límite de 400 líneas sólo para STR-003. Riesgo medio: un diff final grande, que se revisa en cuatro puntos de control.
- **Q-X-70 (a):** seis bloques en `slice/str-003-native-failure`, sin segundo trait ni puente. Ninguna decisión de arquitectura de ADR-0002 cambia, ni el plazo de eliminación. Stash se reanuda al integrar la rama.
- Las preguntas de API de B5, Q-MBX-17 incluida, se presentaron en un lote aparte, que el Owner respondió (todas (a)).

## STR-003, bloque B5 (2026-12-18): lote de decisiones pendientes

Respondidas por el Owner el 2026-12-18, todas (a); el registro está en `docs/decisions/owner-decisions.tsv`. Alternativas completas en los `*.decisions.tsv`.

| Decisión | Recomendada | Qué cambia | Riesgo si resulta mal |
|---|---|---|---|
| Q-SUP-22 — Subclases del usuario de los fallos del runtime | (a) | El decider por defecto reinicia un error que en Pekko se detendría por herencia; dos grabaciones lo muestran | Medio |
| Q-MBX-17 — Fallos de la cola del usuario (ya propuesta) | (a) | Nada: todo panic se contiene y se informa; Pekko termina la JVM con los fatales | Medio |
| Q-DSP-13 — Rechazo del executor | (a) | `execute` y `actor_of` devuelven un error tipado; un nombre más en `ErrorClass` hasta el primer release | Bajo |
| Q-SYS-11 — Error de la terminación | (a) | `TerminationError` y `AlreadyTerminated` sustituyen a `Throwable` | Bajo |
| Q-SCH-17 — `SchedulerException` al cerrar | (a) | Una regla sin productor desaparece | Bajo |
| Q-EVT-13 — Loggers | (a) | La causa es `&(dyn Error)`; un nivel inválido es un error devuelto | Bajo |

Para informar, sin pregunta nueva, porque está en el plan aceptado (NF-15, «broken invariant»): un dispatcher con menos de cero habitantes se informa igual que hoy y después entra en pánico con `panic!`, así que a partir de B5 también se ejecuta el panic hook de la aplicación.

## STR-003, cierre (2026-12-18): lote consolidado de divergencias con el oráculo

Auditoría completa en `docs/evidence/slices/str-003-oracle-audit.md`. El replay de la CLI sobre el candidato no tiene diferencias nuevas (3828/3828 aplicables, 3 no aplicables, 8 diferencias aprobadas anteriores a la rama). Lo que sigue son las diferencias que no cubre una decisión, dos del oráculo y dos que halló la revisión C4 sobre los criterios 4 y 10; ninguna está respondida.

| Decisión | Recomendada | Qué cambia | Riesgo si resulta mal |
|---|---|---|---|
| Q-SCH-18 — Comparación de `SCH-TR-09` | (a) | Una comparación del oráculo sin contraparte nativa se omite y se nombra | Bajo |
| Q-SCH-19 — Clase, causa e identidad de lo que lanza una tarea del oráculo | (a) | Once comparaciones de goldens se escriben con `RuntimeException`, sin cadena de causas y sin identidad | Bajo |
| Q-SYS-12 — Variantes de `TerminationError` sin productor | (b) | Se quita `GuardianFailed`, para el que no hay productor previsto; `SchedulerStopped` sigue bajo la excepción de `CloseError::Stopped` hasta S-B1. (a) las mantiene a ambas, con una excepción sin fin para `GuardianFailed`. (b) enmienda Q-SYS-11 (a), cambia `BubbleWalker::stop` y dos tests | Bajo |
| Q-SUP-23 — `RuntimeError::CellNotMade(Failure)` y el criterio 4 | (a) | Se acepta una causa de tipo `Failure` dentro de un error del runtime y se amplía la redacción del criterio | Bajo |

Para informar, sin pregunta nueva: el texto de Q-MBX-17 decía que todo panic se contiene y se informa. El panic de una tarea del pool se contiene y se descarta, como antes de la migración (`dispatch/dispatcher.rs:217`); la opción (a) no lo cambia.

## RAT-01 (2026-12-19): Q-X-71 a Q-X-76, ratificación estratégica del Owner tras AUD-01R

Línea base auditada: `6c8d93bdaa378b96ef2c5eeac9de14d762d8a888` (AUD-01R: APPROVED_WITH_FINDINGS). El Owner registró las seis filas como `accepted` en `owner-decisions.tsv` el 2026-12-19 (idénticas a las preparadas más abajo). Identificadores sobre el máximo (Q-X-70) de `docs/decisions/register.tsv`. Las decisiones no seleccionadas quedan pendientes: no se infiere ninguna otra autorización.

Texto literal del Owner:

> Como Owner, ratifico exclusivamente las siguientes decisiones:
>
> - M1 será Syntegrity Platform Ready, incluyendo runtime distribuido.
> - Designar cf7c621e como M0 Certified Baseline.
> - Mantener los contratos como fuente de verdad técnica y GitHub como gestor operativo.
> - Autorizar el cierre del issue #283 con evidencia.
> - Resolver las ocho divergencias en un Owner batch independiente.
> - Autorizar AUD-02 con el alcance distribuido y sin implementación.
>
> Las decisiones no seleccionadas quedan pendientes.

| Decisión | Ratifica | Sustituye o modifica (sólo lo que contradice) |
|---|---|---|
| Q-X-71 | M1 Syntegrity Platform Ready, con runtime distribuido | La definición de M1 de Q-X-36 y la cláusula de Q-X-39 que deja la distribución fuera de M1. Conserva Q-X-37 (Typed obligatorio), Q-X-38, Q-X-11 y Q-X-8 |
| Q-X-72 | M0 Certified Baseline = `cf7c621ef3778d8b95c873fc78fa0736fd1c054f` | Aplica Q-X-41; no la modifica |
| Q-X-73 | Contratos y registros como fuente técnica; GitHub como gestor operativo | Ninguna |
| Q-X-74 | Cierre de #283 con evidencia (hecho el 2026-12-19, verificado: CLOSED, COMPLETED) | Ninguna |
| Q-X-75 | Las ocho divergencias se resuelven en un lote del Owner independiente | Ninguna; ninguna de las ocho cambia de estado |
| Q-X-76 | AUD-02, sólo investigación | Ninguna |

Lo que Q-X-71 no hace: no fija el cierre de dependencias, los módulos, el orden, los hitos intermedios ni los criterios de aceptación (los determinan AUD-02, AUD-02R, AUD-03, AUD-04 y AUD-05); no declara obligatorio ningún módulo distribuido de Pekko; no redefine M2, M3 ni M4 (queda por conciliar la cláusula de distribución de M2, la fila SCALE de la correspondencia histórica y el solapamiento de M1 con M3 y M4); no modifica D-PR-11 ni aprueba Durable State; no responde D-PR-5, D-PR-7, D-PR-9, D-PR-10, Q-X-57 ni ADX-001. R-020 queda atendido por esta decisión, sujeto a la integración documental.

Lo que Q-X-72 no hace: la certificación pertenece al SHA `cf7c621e` y no se transfiere a `6c8d93bd` aunque tengan el mismo árbol (`19000202a1aebd92b0f6e18da3f5de467b658281`, Q-X-41). Cuatro mutantes incrementales no certifican toda la refactorización STR-003. No se declaran cumplidos otros criterios de M0. R-034 queda atendido, sujeto a la integración documental.

Lo que Q-X-73 no hace: no crea hitos, épicas, etiquetas ni issues; la conciliación operativa (R-007) es de STR-006 tras la investigación y la planificación. Un PR mergeado o un issue cerrado no completan un contrato.

Q-X-75 pendientes para el lote independiente (estado actual intacto, sin recomendación del auditor como autorización): Q-EVT-9, Q-MBX-20, Q-CELL-12, Q-SCH-5, Q-SUP-10, Q-SUP-14, Q-SER-8 y Q-SUP-5. R-021 sigue abierto. El lote debe aportar el comportamiento real de Pekko y de Rakka, evidencia de fuente y de tests, alternativas, implicaciones de compatibilidad, recomendación y la decisión explícita del Owner.

Q-X-76 excluye: implementación en Rust, ratificación de arquitectura, elección de base de datos o de transporte, ratificación de Tokio, selección o fijación de upstreams externos, identificadores permanentes de contrato, alcance final de hitos y creación de backlog en GitHub. Las áreas a investigar no son alcance ratificado.

Filas para `docs/decisions/owner-decisions.tsv` (columnas `id`, `status`, `decided_on`, `decided_by`, `decision`, separadas por tabulador):

```text
Q-X-71	accepted	2026-12-19	Owner (instrucción en la sesión)	Se ratifica (a). M1 será Syntegrity Platform Ready, incluyendo runtime distribuido. El alcance, el cierre de dependencias y los criterios se determinan en AUD-02 a AUD-05; no se redefinen M2, M3 ni M4. Texto literal en docs/owner-batch-02.md, sección RAT-01.
Q-X-72	accepted	2026-12-19	Owner (instrucción en la sesión)	Se ratifica (a). cf7c621ef3778d8b95c873fc78fa0736fd1c054f es el M0 Certified Baseline; la certificación no se transfiere a 6c8d93bd (Q-X-41). Texto literal en docs/owner-batch-02.md, sección RAT-01.
Q-X-73	accepted	2026-12-19	Owner (instrucción en la sesión)	Se ratifica (a). Los contratos son la fuente de verdad técnica y GitHub el gestor operativo. Texto literal en docs/owner-batch-02.md, sección RAT-01.
Q-X-74	accepted	2026-12-19	Owner (instrucción en la sesión)	Se ratifica (a). Cierre del issue #283 con evidencia; sólo #283. Texto literal en docs/owner-batch-02.md, sección RAT-01.
Q-X-75	accepted	2026-12-19	Owner (instrucción en la sesión)	Se ratifica (a). Las ocho divergencias se resuelven en un Owner batch independiente; ninguna cambia de estado. Texto literal en docs/owner-batch-02.md, sección RAT-01.
Q-X-76	accepted	2026-12-19	Owner (instrucción en la sesión)	Se ratifica (a). AUD-02 con alcance distribuido, sólo investigación y sin implementación. Texto literal en docs/owner-batch-02.md, sección RAT-01.
```

## AUD-03C (2026-12-20): Q-X-77 a Q-X-79, interoperabilidad, formatos persistidos y contexto

El Owner registró las tres filas como `accepted` en `owner-decisions.tsv` el 2026-12-20. Las decisiones no seleccionadas quedan pendientes: no se infiere ninguna otra autorización.

Texto literal del Owner (D-1 y D-2, encargo AUD-03C — Owner Ratification and AUD-03G.1 Preparation, SHA-256 4b131942a73aeab35f34c3972ca4a5fa7d2d5b5ad0b5cbd0807ab59241ad50d6):

> ### D-1 — OQ-03A-03: interoperabilidad de clusters
>
> Decisión: B.
>
> No se requiere un cluster mixto compuesto por nodos Rakka y nodos Apache Pekko JVM.
>
> Rakka deberá definir sus propias garantías de interoperabilidad entre nodos compatibles.
>
> La preservación de conceptos, identificadores o convenciones de Pekko podrá evaluarse cuando tenga valor arquitectónico, sin convertirla en una obligación de compatibilidad binaria.
>
> Los nodos incompatibles deberán rechazarse mediante un comportamiento explícito y diagnosticable.
>
> La interoperabilidad con clusters Pekko queda fuera del alcance actual.
>
> ### D-2 — OQ-03A-04 / D-PR-10: formatos persistidos
>
> Decisión: B.
>
> Rakka no está obligado a leer ni producir los mismos bytes persistidos que Apache Pekko.
>
> Se autoriza diseñar formatos de persistencia propios, explícitamente versionados y sujetos a garantías de evolución y recuperación.
>
> Separar rigurosamente:
>
> - Equivalencia semántica.
> - Compatibilidad de API.
> - Compatibilidad de protocolo de red.
> - Compatibilidad de formatos persistidos.
> - Compatibilidad entre versiones de Rakka.
>
> D-PR-10 debe aplicarse exclusivamente dentro de su alcance sobre formatos persistidos.
>
> La decisión no autoriza excepciones generales a los contratos semánticos ni a los oráculos existentes.
>
> Cuando corresponda, AUD-03G.1 deberá proponer una forma de verificar equivalencia semántica sin exigir identidad binaria con Pekko.
>
> No se autoriza modificar todavía los oráculos ni sus golden files.

Texto literal del Owner (OQ-03A-06, encargo AUD-03C-FIX):

> 4. Acepto OQ-03A-06, alternativa X1 + X3, incluyendo la preservación del sobre de mensaje y la separación entre contexto y autoridad.

Texto literal posterior relacionado del Owner (encargo AUD-03C-CLOSE, cláusulas 5 a 7):

> 5. Ratifico OQ-R-01, alternativa (iii): CTX-01, CTX-02 y CTX-06. Las restantes reglas serán decididas en sus etapas correspondientes.
> 6. Ratifico OQ-R-02 como principio arquitectónico, conservando las once fronteras de propagación como propuestas.
> 7. Ratifico OQ-R-03: las colas deben preservar el sobre original del mensaje.

Resolución explícita del Owner sobre el alcance de OQ-03A-06 (encargo AUD-03G.1 — Owner Ratification and Registry Authorization, RC-01, SHA-256 fa077c218188f42d48efbc5de2f60a15fc407012f5ee5ba6ab99528d6289c495):

> Confirmo el alcance estrecho de OQ-03A-06.
>
> La resolución X1 + X3 debe interpretarse dentro de las cláusulas posteriores ratificadas del Owner:
>
> - CTX-01.
> - CTX-02.
> - CTX-06.
> - OQ-R-02 como principio.
> - OQ-R-03 dentro de su alcance ratificado.
>
> CTX-03, CTX-04, CTX-05, CTX-07 y PB-01 a PB-11 no se consideran ratificados por esta resolución.
>
> La decisión específica OD-G1-08 alcanza únicamente la parte de formatos de PB-10 definida anteriormente.
>
> Preservar todas las fuentes del conflicto y registrar esta resolución explícita, sin alterar el texto histórico.

Fuentes del conflicto que resuelve RC-01. Se conservan; su texto histórico no se altera:

| Fuente | Naturaleza | Qué dice |
|---|---|---|
| AUD-03C-FIX/owner-authorization.md §3, línea 62 | Lectura del autor, corregible por el Owner | Interpreta X1 + X3 como aceptación de CTX-01 a CTX-07 completas |
| AUD-03C-CLOSE/owner-ratification.md §1, cláusulas 5 a 7 | Texto literal del Owner, posterior | Ratifica OQ-R-01 (iii) con CTX-01, CTX-02 y CTX-06; OQ-R-02 como principio; OQ-R-03 |
| AUD-03C-CLOSE/owner-ratification.md §5, línea 77 | Texto del autor | Enumera OQ-03A-06 (X1 + X3) entre las decisiones que siguen en pie, sin acotar su alcance |

Lectura arquitectónica (no es texto del Owner): siguen como propuesta CTX-03, CTX-04, CTX-05 y CTX-07, y las once fronteras de propagación PB-01 a PB-11. La parte de formatos de PB-10 fue ratificada aparte por el Owner (OD-G1-08, AUD-03G.1) y no se registra en esta sección.

| Decisión | Ratifica | Sustituye o modifica |
|---|---|---|
| Q-X-77 | OQ-03A-03 = (b) | Ninguna |
| Q-X-78 | OQ-03A-04 y D-PR-10 = (b) | Responde D-PR-10, abierta en docs/platform-ready.md y en Q-X-71 |
| Q-X-79 | OQ-03A-06 = X1 + X3, con el alcance estrecho confirmado en RC-01 | Ninguna. Fija cuál de las lecturas de las fuentes anteriores se registra |

## AUD-03DE (2026-12-21): Q-X-80 a Q-X-98, Q-X-100, Q-X-101 y Q-X-57 (alcance), control conjunto D/E

Decisiones del Owner sobre el control conjunto D/E (DG-A1, DG-A2, DG-B1 a DG-B5, DG-C1 a DG-C7, NO LEGACY BY DEFAULT con su relación con Q-X-38, resoluciones finales OC-FINAL-01 a OC-FINAL-03 y disposiciones de proceso). Los identificadores los asignó el Owner (mensaje AUD-03DE-REGISTRY, §4); Q-X-99 queda excluido por uso como centinela en tests. Los textos literales se copiaron por programa desde los paquetes sellados AUD-03DE-CLOSE y AUD-03DE-JOINT-FINAL y desde el mensaje del Owner; el texto de cada fila de `owner-decisions.tsv` se obtiene de ellos normalizando saltos de línea. Las lecturas del Architect están sólo en `classic-foundation.decisions.tsv`.

### Q-X-57 — Persistencia independiente del almacenamiento (alcance)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §7 Q-X-57):

> Ratifico REG-Q-02, alternativa (a).
>
> Q-X-57 queda accepted exclusivamente respecto del principio de independencia del almacenamiento.
>
> Las declaraciones particulares de proveedores permanecen separadas y pendientes cuando corresponda.
>
> No considerar ratificada ninguna declaración de proveedor adicional mediante esta decisión.

### Q-X-80 — Nivel de promesa de G1: sin resultado absoluto

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción):

> Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, G1):

> No se promete como resultado absoluto una única entidad activa por identificador.
>
> Se ratifican los mecanismos semánticos enumerados en JM-G1, conservando sus supuestos, limitaciones y contraejemplos.
>
> Distinguir prevención por tiempo, prevención por protocolo y detección con reacción.

### Q-X-81 — Línea base del journal; PD-11 y PD-06 opcionales; RF-14 no adoptado

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción):

> Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, G2):

> La exclusión de escritura es una capacidad opcional del proveedor, no una exigencia universal.
>
> Cuando se ofrece:
>
> - El almacenamiento emite épocas durables, monotónicas y linealizables por persistence id.
> - La recuperación obtiene la época antes de leer el número de secuencia más alto y reproducir eventos.
> - Toda escritura y eliminación de eventos y snapshots lleva la época.
> - La validación de la época y la mutación protegida son atómicas.
> - Únicamente se acepta la época vigente efectivamente concedida.
> - Se rechazan las operaciones sin época, con época obsoleta o con época no concedida.
> - La negativa debida a una época obsoleta se informa como fallo de la operación correspondiente.
> - Se conserva la distinción entre fallo de escritura y rechazo de escritura.
> - El fallo de persistencia de una encarnación obsoleta debe seguir el contrato de terminación correspondiente.
>
> La encarnación que obtuvo la época vigente tiene autoridad de escritura, aunque no sea la que el runtime distribuido considera actualmente propietaria.
>
> No se garantiza disponibilidad ante competencia entre encarnaciones.
>
> Incorporar JX-G2-09, incluyendo epoch ping-pong, como contraejemplo INFERRED no ejecutado.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, Otras capacidades):

> PD-11 y PD-06 permanecen como capacidades opcionales declaradas.
>
> No se adopta RF-14.

### Q-X-82 — Exclusión de escritura como capacidad opcional declarada, con autoridad de escritura e informe de rechazo

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción):

> Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, G2):

> La exclusión de escritura es una capacidad opcional del proveedor, no una exigencia universal.
>
> Cuando se ofrece:
>
> - El almacenamiento emite épocas durables, monotónicas y linealizables por persistence id.
> - La recuperación obtiene la época antes de leer el número de secuencia más alto y reproducir eventos.
> - Toda escritura y eliminación de eventos y snapshots lleva la época.
> - La validación de la época y la mutación protegida son atómicas.
> - Únicamente se acepta la época vigente efectivamente concedida.
> - Se rechazan las operaciones sin época, con época obsoleta o con época no concedida.
> - La negativa debida a una época obsoleta se informa como fallo de la operación correspondiente.
> - Se conserva la distinción entre fallo de escritura y rechazo de escritura.
> - El fallo de persistencia de una encarnación obsoleta debe seguir el contrato de terminación correspondiente.
>
> La encarnación que obtuvo la época vigente tiene autoridad de escritura, aunque no sea la que el runtime distribuido considera actualmente propietaria.
>
> No se garantiza disponibilidad ante competencia entre encarnaciones.
>
> Incorporar JX-G2-09, incluyendo epoch ping-pong, como contraejemplo INFERRED no ejecutado.

Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-01, autoridad de escritura):

> Confirmo la interpretación de FF-02.
>
> Distinguir:
>
> 1. Época vigente: última época emitida durablemente por el almacenamiento para ese persistence id.
> 2. Época conocida: época efectivamente recibida por una encarnación.
> 3. Autoridad de escritura: capacidad de presentar la época vigente concedida y superar su validación atómica junto con la operación.
>
> La pérdida de la respuesta que concede una época no restablece la validez de épocas anteriores.
>
> No se promete recuperación automática de esa autoridad, disponibilidad ni un mecanismo concreto de reintento o adquisición idempotente.
>
> Incorporar el caso de pérdida de respuesta como contraejemplo INFERRED, no ejecutado.

Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-02, operaciones no autorizadas):

> Toda operación protegida que presente una época ausente, obsoleta o no concedida debe ser rechazada por el almacenamiento e informada al runtime como fallo de la operación correspondiente, no como rechazo recuperable del contrato de persistencia.
>
> No extender automáticamente a fallos de snapshots o eliminaciones las consecuencias propias de un fallo de escritura de eventos.

### Q-X-83 — Exposición de capacidades y capacidades exigidas

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción):

> Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, Selección de garantías):

> Ratifico la opción adicional R-08, apartado (5b).
>
> El runtime expone las capacidades declaradas de cada proveedor.
>
> Un despliegue puede exigir determinadas capacidades y debe rechazar el arranque si el proveedor no ofrece alguna de las exigidas.
>
> No se permite degradación silenciosa de garantías requeridas.

### Q-X-84 — Evidencia de las capacidades añadidas

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, introducción):

> Ratifico A1-e conforme al texto enmendado de AUD-03DE-JOINT-R-owner-decisions.md, con las siguientes precisiones vinculantes.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §5 Ratificación DG-A1, Evidencia):

> Las capacidades nativas añadidas son V-02 y requieren conformidad EC-6.
>
> La declaración del proveedor por sí sola no constituye evidencia.
>
> Incorporar los escenarios de R-22:
>
> - Adquisición concurrente de épocas.
> - Escritura concurrente con incremento de época.
> - Recuperación iniciada por una encarnación obsoleta.
>
> Estas capacidades no demuestran G1 ni protegen efectos externos G3.

### Q-X-85 — Oferta y valor predeterminado del filtro de replay

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §6 Ratificación DG-A2):

> Ratifico el ofrecimiento de los cuatro modos de replay filter:
>
> - repair-by-discard-old
> - fail
> - warn
> - off
>
> Selecciono A2-ii: fail como valor predeterminado de Rakka.
>
> Autorizo expresamente esta divergencia respecto del valor predeterminado de Pekko, motivada por evitar la recuperación automática de un estado potencialmente inconsistente mediante descarte de eventos.
>
> La semántica de los cuatro modos conserva sus respectivos contratos documentados.
>
> repair-by-discard-old permanece disponible mediante elección explícita.
>
> Incorporar la aclaración de R-09 a FP-03 para el modo que permite descarte, así como las limitaciones de R-21.
>
> Las reglas efectivas completas del filtro, incluyendo los descartes del escritor actual con secuencias inferiores, prevalecen sobre cualquier resumen incompleto.
>
> El descarte no constituye protección frente a pérdida de eventos confirmados.
>
> El filtro sólo actúa durante replay del journal.
>
> No protege snapshots, consultas ni eventos ya liberados de su ventana.
>
> FP-09c queda confirmado exclusivamente para registros no decodificables.
>
> No elevar los estados INFERRED o NOT VERIFIED por ejecución.

### Q-X-86 — Estado del coordinador, CPX-03 y almacenes de remember-entities

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción):

> Ratifico los textos del revisor independiente, con sus enmiendas, para:

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B1):

> - DG-B1: OQ-03A-10 (a), CPX-03 (a), DG-B1-S (s1). Incorporar R-13.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor):

> Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos):

> No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.

### Q-X-87 — Contrato de transporte antes del mecanismo

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción):

> Ratifico los textos del revisor independiente, con sus enmiendas, para:

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B2):

> - DG-B2: OQ-03A-07 (d), OQ-03A-08 (a). Incorporar R-12.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor):

> Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos):

> No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.

### Q-X-88 — Frontera de nodo y contexto

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción):

> Ratifico los textos del revisor independiente, con sus enmiendas, para:

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B3):

> - DG-B3: CTX-05 (a), PB-10 (a), RV-01 (b), C-E-05 (a).

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor):

> Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos):

> No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.

### Q-X-89 — Identidad, versionado y admisión de formatos

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción):

> Ratifico los textos del revisor independiente, con sus enmiendas, para:

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B4):

> - DG-B4: FP-05 (a), C-E-07 (a), FP-R2 (a), C-E-08 (b), IDB-01 (b), MOM-01 (c) con carrier (a1), MOM-01-S (r1) con la aclaración R-11.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor):

> Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos):

> No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.

### Q-X-90 — Independencia del almacenamiento y alcance de persistencia

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, introducción):

> Ratifico los textos del revisor independiente, con sus enmiendas, para:

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, DG-B5):

> - DG-B5: C-E-03 (a), C-E-04 (a), C-E-11 (a).

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, C-E-03):

> C-E-03 queda ratificada conjuntamente con DG-A1.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, declaraciones de proveedor):

> Preservar las declaraciones de proveedor no ratificadas como obligaciones pendientes y las garantías dependientes como condicionales.

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §7, contratos y formatos):

> No considerar la selección de contratos y formatos como selección de motor de transporte o base de datos.

### Q-X-91 — Valores seguros por defecto y vía de evidencia (diferida)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C1):

> Diferida expresamente por el Owner (DG-C1): SEC-01 a SEC-04 hasta la épica de transporte y seguridad, y NOC-01 hasta AUD-03G.2.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-92 — Mecanismos de transporte accidentales (diferida)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C2):

> Diferida expresamente por el Owner (DG-C2): CPX-01 y CPX-02 hasta la épica de transporte, sujetas a Q-X-38 y NO LEGACY BY DEFAULT.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-93 — Alcance de la evidencia, oráculo e inyección de fallos (diferida)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C3):

> Diferida expresamente por el Owner (DG-C3):
>
> - ORC-01 hasta AUD-03G.2.
> - C-E-09 hasta antes de cualquier slice del oráculo de persistencia.
> - C-E-10 hasta AUD-03G.2.
> - D-PR-8 permanece sin cambios.
> - La tarea de inyección de fallos requiere autorización separada bajo Q-X-46.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-94 — Calificadores de recuperación (diferida)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C4):

> Diferida expresamente por el Owner (DG-C4): C-E-06 Q1, Q3, Q4, FP-06d y FP-09d hasta antes del cierre de las garantías de recuperación.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-95 — Detalles de formatos persistidos (diferida)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C5):

> Diferida expresamente por el Owner (DG-C5): ventana de compatibilidad hacia adelante de C-E-07, subpregunta de rolling update de C-E-08 y C-E-12 hasta antes del primer codec persistido nativo. C-E-13 hasta antes del primer registro persistido.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-96 — Lado de lectura (diferida)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C6):

> Diferida expresamente por el Owner (DG-C6): C-E-02 hasta que se haya investigado Projection en una tarea autorizada y antes de establecer contratos del read side. Los contratos de query E-G-25 y E-G-26 permanecen vigentes.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-97 — Puerta de inventario INV-01 antes de implementar filas distribuidas (DG-C7)

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, DG-C7):

> Ratifico DG-C7: INV-01 constituye una condición previa obligatoria para cualquier implementación de filas distribuidas. La clasificación de deprecaciones y legacy es parte del inventario. No autorizo todavía la ejecución del inventario ni eliminaciones de código.

Texto literal del Owner (mensaje AUD-03DE-REGISTRY, §5 Resolución B2, párrafo compartido):

> Ratifico REG-Q-01, alternativa (a).
>
> Los siguientes diferimientos son decisiones accepted del Owner. Esto no implica aceptación anticipada de las funcionalidades diferidas.

### Q-X-98 — NO LEGACY BY DEFAULT

Texto literal del Owner (AUD-03DE-JOINT-FINAL, principio NO LEGACY BY DEFAULT):

> Incorporo el siguiente principio arquitectónico transversal y vinculante para Rakka Platform:
>
> NO LEGACY BY DEFAULT.
>
> 1. Rakka no tiene como objetivo la compatibilidad con versiones históricas de Apache Pekko ni la migración de aplicaciones existentes.
>
> 2. Queda excluida por defecto la incorporación de APIs, módulos, mecanismos y configuraciones formalmente deprecados, obsoletos o mantenidos exclusivamente por retrocompatibilidad histórica.
>
> 3. Cuando un mecanismo deprecado sostenga una garantía semántica relevante, preservar la garantía mediante su alternativa vigente o una solución nativa de Rust.
>
> 4. No confundir una API madura y vigente con una API obsoleta.
>
> 5. Toda excepción requiere justificación arquitectónica, evidencia y autorización expresa del Owner.
>
> 6. Incorporar esta política a los futuros inventarios, contratos, épicas, issues y criterios de aceptación de la Factory.
>
> 7. Revisar su impacto sobre las decisiones pendientes de D/E, especialmente CPX-03, y trasladar la obligación de clasificación al inventario INV-01.
>
> 8. Las exclusiones deberán quedar trazadas a evidencia de deprecación u obsolescencia y a las garantías afectadas.
>
> 9. El código existente deberá inventariarse antes de eliminarse. No se autoriza ninguna eliminación automática ni refactorización en esta etapa.

Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-03, NO LEGACY BY DEFAULT y Q-X-38):

> El principio NO LEGACY BY DEFAULT constituye autorización expresa por categoría para excluir APIs, módulos, mecanismos y configuraciones formalmente deprecados, con evidencia verificable.
>
> Para esa categoría no se requiere una nueva autorización individual del Owner por cada elemento.
>
> Esta autorización no elimina las exigencias de Q-X-38 sobre evidencia, trazabilidad, preservación de garantías y revisión independiente.
>
> Si la obsolescencia no está formalmente acreditada, existe ambigüedad o la exclusión cambia una garantía esencial, se mantiene la autorización individual.
>
> No se autoriza eliminar automáticamente código existente.
>
> La clasificación e inventario deben preceder cualquier eliminación.
>
> Preparar la relación normativa explícita con Q-X-38 en RP-19 y RP-20.
>
> No interpretar la antigüedad, comentarios históricos o referencias a retrocompatibilidad como prueba suficiente de deprecación.

### Q-X-100 — Relación de NO LEGACY BY DEFAULT con Q-X-38

Texto literal del Owner (AUD-03DE-CLOSE, OC-FINAL-03, NO LEGACY BY DEFAULT y Q-X-38):

> El principio NO LEGACY BY DEFAULT constituye autorización expresa por categoría para excluir APIs, módulos, mecanismos y configuraciones formalmente deprecados, con evidencia verificable.
>
> Para esa categoría no se requiere una nueva autorización individual del Owner por cada elemento.
>
> Esta autorización no elimina las exigencias de Q-X-38 sobre evidencia, trazabilidad, preservación de garantías y revisión independiente.
>
> Si la obsolescencia no está formalmente acreditada, existe ambigüedad o la exclusión cambia una garantía esencial, se mantiene la autorización individual.
>
> No se autoriza eliminar automáticamente código existente.
>
> La clasificación e inventario deben preceder cualquier eliminación.
>
> Preparar la relación normativa explícita con Q-X-38 en RP-19 y RP-20.
>
> No interpretar la antigüedad, comentarios históricos o referencias a retrocompatibilidad como prueba suficiente de deprecación.

### Q-X-101 — Disposiciones de proceso

Texto literal del Owner (AUD-03DE-JOINT-FINAL, §9 Disposición de proceso):

> - DV-J-01 y R-18: registrar el acceso más amplio de lo autorizado como desviación. No se autoriza retroactivamente.
> - R-19: acepto utilizar la revisión realizada por una sesión distinta y un modelo diferente, reconociendo los límites de independencia por familia de modelos y entorno compartido.
> - R-16 y R-20: conservar como limitaciones de evidencia.
> - PO-01: aceptar únicamente la resolución documental acreditada por los paquetes sellados. El conflicto de memoria permanece abierto y no podrá actuar como fuente normativa.
>
> No borrar ni alterar el historial de desviaciones.

Texto literal del Owner (AUD-03DE-CLOSE, §10 Disposición de proceso):

> Acepto utilizar la evidencia documental disponible para el cierre arquitectónico.
>
> Las desviaciones DV-F-01, DV-F-02, DV-F-04 y las heredadas registradas en DOJ-15 quedan calificadas como desviaciones o limitaciones de proceso, según corresponda.
>
> Su aceptación para este cierre no constituye autorización retroactiva y no elimina sus registros.
>
> Conservar todos los ítems FRP y FRL.
>
> No modificar mecanismos de control ni limpiar archivos externos.

| Decisión | Propuesta del paquete | Estado | Depende de |
|---|---|---|---|
| Q-X-57 | REG-Q-02 (a) | accepted | alcance: sólo el principio de independencia del almacenamiento |
| Q-X-80 | REG-DE-01 | accepted_with_changes | ninguna |
| Q-X-81 | REG-DE-02 | accepted_with_changes | Q-X-82 |
| Q-X-82 | REG-DE-03 | accepted_with_changes | Q-X-81; Q-X-84 |
| Q-X-83 | REG-DE-04 | accepted | Q-X-82 |
| Q-X-84 | REG-DE-05 | accepted | Q-X-82 |
| Q-X-85 | REG-DE-06 | accepted_with_changes | ninguna |
| Q-X-86 | REG-DE-07 | accepted_with_changes | Q-X-98 |
| Q-X-87 | REG-DE-08 | accepted_with_changes | ninguna |
| Q-X-88 | REG-DE-09 | accepted | ninguna |
| Q-X-89 | REG-DE-10 | accepted_with_changes | ninguna |
| Q-X-90 | REG-DE-11 | accepted | ninguna |
| Q-X-91 | REG-DE-12 | accepted | ninguna |
| Q-X-92 | REG-DE-13 | accepted | Q-X-98 |
| Q-X-93 | REG-DE-14 | accepted | ninguna |
| Q-X-94 | REG-DE-15 | accepted | ninguna |
| Q-X-95 | REG-DE-16 | accepted | ninguna |
| Q-X-96 | REG-DE-17 | accepted | ninguna |
| Q-X-97 | REG-DE-18 | accepted | Q-X-98 |
| Q-X-98 | REG-DE-19 | accepted | Q-X-100 |
| Q-X-100 | REG-DE-20 | accepted | Q-X-98 |
| Q-X-101 | REG-DE-21 | accepted | ninguna |

Las decisiones no seleccionadas quedan pendientes: no se infiere ninguna otra autorización.

## KCR-01-S1b (2026-12-22): Q-EVT-14, ratificada como OQ-R-04

Respondida por el Owner el 2026-12-22; no queda pendiente. El 2026-12-23 autorizó registrarla con este id. Texto literal en `docs/decisions/owner-decisions.tsv`; alternativas en `classic-system.decisions.tsv`.

## KCR-01-S2 (2026-12-23): Q-EVT-15, panic del Drop de un suscriptor que EventStream libera

Ratificada por el Owner el 2026-12-23; no queda pendiente. Registro en `docs/decisions/owner-decisions.tsv`; alternativas en `classic-system.decisions.tsv`. Texto literal:

> When publish or unsubscribe releases removed subscriber entries: No user destructor may execute while the subscribers mutex is held. Each removed entry must be released synchronously outside the mutex. Each release must be individually protected using the existing drop_guarded helper. An unwind panic from a destructor must not interrupt event delivery, propagate to the caller or render the EventStream unusable. Existing panic reporting must be preserved without changing the global panic hook. Remaining removed entries must still be released. I acknowledge the limitations regarding panic=abort and panics during destruction of panic payloads. This authorization is strictly scoped to KCR-01-S2. It does not establish a global panic suppression policy for Rakka.

## Recepción de Typed (2026-12-23): Q-T-BEH-7, ratificada, y Q-T-ADP-4, pendiente

**Q-T-BEH-7.** Ratificada por el Owner el 2026-12-23 (#864); no queda pendiente. Registro en `docs/decisions/owner-decisions.tsv`; alternativas en `typed-core.decisions.tsv`. Texto literal:

> Como Owner ratifico la decisión técnica de CP-10 (#864): - Shared<M> por valor para la recepción de mensajes. - tell y tell_shared como métodos separados. - Sin exigir M: Clone. - Preservar las restricciones de Send y Sync. - Sin comprometer todavía Fn, FnMut ni ActorContext. Acepto el veredicto APPROVED_WITH_NON_BLOCKING_FINDINGS.
>
> No decidir unilateralmente el tratamiento de tipos ajenos. No presentar los microbenchmarks como garantías del runtime.

**Q-T-ADP-4.** Pendiente del Owner: qué ocurre cuando una referencia clásica envía a un actor tipado un mensaje de otro tipo. Alternativas en `typed-extended.decisions.tsv`, sin recomendación.

## Evaluación de Behavior en Typed (2026-12-24): Q-T-BEH-8, propuesta

**Q-T-BEH-8.** Pendiente del Owner: cuándo se liberan las fábricas de una cadena diferida mientras se evalúa. Propuesta (lo que hace #910): `start` libera una fábrica antes de ejecutar la siguiente y `canonicalize` conserva solo el `Behavior` anterior. No está ratificada; decidir antes de publicar `setup`. Alternativas en `typed-core.decisions.tsv`.

## Destrucción de Behavior en Typed (2026-12-24): Q-T-BEH-9, propuesta

**Q-T-BEH-9.** Pendiente del Owner: qué semántica de destrucción tiene un `Behavior` cuando su liberación deja de consumir pila (#911, `a3e6ea2c`, sin integrar). El Owner autorizó registrar estos seis puntos, no los ratificó. Cada uno se responde por separado. Alternativas en `typed-core.decisions.tsv`.

Común a los seis:

- **Base (`1dd08011`):** `Behavior` no tiene `Drop` propio; sus capturas se destruyen por recursión, en el acto. Una cadena profunda desborda la pila y termina el proceso.
- **Pekko:** no hay contrato equivalente. Libera el recolector de basura, sin orden ni momento definidos; lo que un actor debe cerrar se cierra con `PostStop`. Por eso no hay un comportamiento de Pekko contra el que medir paridad.
- **Contratos afectados:** AT-BEH-011 (intérprete), AT-BEH-007 (`setup`) y AT-BEH-008.1 (`receive`). Ninguno cambia de estado.
- **Alcance actual:** ninguna API pública construye un `Behavior` con capturas, así que hoy sólo lo observan las pruebas del crate. `setup` y `receive` no se exponen sin respuesta a estos puntos y a Q-T-BEH-8.

### D1 — Destrucción anidada diferida

- **Base:** un `Behavior` que un `Drop` del usuario suelta queda destruido antes de la instrucción siguiente.
- **#911:** si ese `Drop` corre dentro de una liberación, el `Behavior` espera en la cola del hilo hasta que el `Drop` retorna. Fuera de una liberación no cambia nada.
- **Diferencia observable:** los recursos capturados viven más que la llamada a `drop`. Un `catch_unwind` interno, alrededor de ese `drop`, puede dejar de ver el panic del destructor anidado: sale después, por la liberación externa.
- **Riesgos y límites:** el mismo `Drop` se comporta distinto según quién lo ejecute. De aquí sale D5.
- **Decisión requerida:** aceptar o no que `drop` de un `Behavior` no garantice la destrucción al retornar.

### D2 — Orden de destrucción

- **Base:** un `Behavior` capturado se destruye en su posición entre las demás capturas, con todo lo que posee.
- **#911:** se destruye después de las demás capturas de quien lo posee. Los hermanos conservan el orden en que se soltaron, y lo que posee cada uno va antes que el hermano siguiente.
- **Diferencia observable:** un recurso que está dentro de un `Behavior` capturado se libera después de capturas que antes lo seguían.
- **Riesgos y límites:** Rust no especifica el orden de las capturas de una closure, así que no se promete ninguno. La cola crece con el ancho del grafo (16 MiB medidos con 1.000.000 de hermanos) y reserva memoria dentro de `Drop`; si la reserva falla, el proceso termina.
- **Decisión requerida:** aceptar o no el cambio de orden, y que la documentación pública no prometa ninguno.

### D3 — Tratamiento de panics

- **Base:** el panic de un `Drop` se propaga en el acto. Un segundo panic durante ese unwinding termina el proceso.
- **#911:** la cola se vacía entera y al final se propaga el primer panic; los demás se suprimen. Si el hilo ya estaba en unwinding, también se suprime el primero.
- **Diferencia observable:** el panic sale más tarde y desde la liberación externa, y quien llama no recibe los suprimidos. El panic hook corre igual para cada uno.
- **Riesgos y límites:** **dos panics dentro de la destrucción de la misma closure siguen terminando el proceso**; lo mismo entre las capturas de los dos handlers de un mismo `receive`. La cola sólo separa un `Behavior` de otro. Con `panic=abort` no se captura ninguno.
- **Decisión requerida:** propagar el primero y suprimir el resto (a), o suprimirlos todos como el precedente de Classic (b).

### D4 — Fuga excepcional del payload de un panic

- **Base:** no hay supresión. El payload llega a quien capture el panic, y su `Drop` es asunto de quien lo recibe.
- **#911:** al descartar un payload suprimido, si su propio `Drop` entra en panic, el payload secundario se olvida con `mem::forget`.
- **Diferencia observable:** se pierde la memoria de ese payload secundario y de todo lo que posea; sus destructores no corren nunca.
- **Riesgos y límites:** no es una fuga ordinaria. Exige un payload cuyo `Drop` entra en panic, y se pierde como máximo un payload secundario por cada payload suprimido. Todo lo demás se libera. Destruirlo podría encadenar otro panic, dejar la cola abierta o terminar el proceso.
- **Precedente:** `impl Drop for Inner` en `crates/rakka-actor/src/actor/failure.rs` ya hace lo mismo en Classic. Es un precedente de implementación, no una ratificación de este punto.
- **Decisión requerida:** aceptar o no esa fuga deliberada.

### D5 — Espera síncrona dentro de un destructor del usuario

- **Base:** un `Drop` puede soltar un `Behavior` y esperar a que se liberen sus recursos: ya están liberados cuando empieza a esperar.
- **#911:** si ese `Drop` corre dentro de una liberación, los recursos siguen en la cola y la espera no termina nunca.
- **Escenario (soltar y esperar con `join`):** un valor del usuario posee un `Behavior`, que captura el `Sender` de un canal, y el `JoinHandle` de un hilo que termina al cerrarse ese canal. Su `Drop` suelta el `Behavior` y llama a `join`. Si otro `Behavior` captura ese valor y se libera, el `Sender` no se destruye hasta que el `Drop` retorne, y el `Drop` no retorna hasta que el hilo termine.
- **Diferencia observable:** código correcto en la base se bloquea para siempre, junto con el hilo que ejecuta la liberación.
- **Riesgos y límites:** depende de quién ejecute el `Drop`, así que una prueba aislada del tipo no lo detecta. No hay detección, límite de tiempo ni diagnóstico, y #911 no lo prueba: sólo lo documenta en `release.rs`. **Es una limitación abierta: no está aceptada ni es inofensiva.**
- **Decisión requerida:** resolverla, prohibir el patrón en el contrato público de `setup` y `receive`, o no exponerlos.

### D6 — Destrucción que no termina

- **Base:** si destruir un `Behavior` ejecuta un `Drop` del usuario que crea y suelta otro igual, y así sin fin, cada paso consume pila: termina por desbordarla y el proceso muere.
- **#911:** la liberación es un bucle, así que puede seguir indefinidamente sin agotar la pila.
- **Diferencia observable:** donde antes había un fallo visible, ahora la destrucción no termina. El hilo que la ejecuta queda ocupado y puede dejar sin turno a los demás actores de su dispatcher.
- **Riesgos y límites:** **ser seguro para la pila no garantiza terminar ni acotar los recursos.** Hay consumo de CPU sin fin, y también de memoria si cada paso suelta más de un `Behavior`, porque la cola crece. #911 no lo prueba. No se propone límite, timeout ni cancelación.
- **Distinto de F1:** F1 trata una inicialización que no termina (un `setup` que siempre devuelve otro). D6 trata la destrucción; responder uno no responde el otro.
- **Origen:** hallazgo in-3 de la revisión independiente de #911.
- **Decisión requerida:** aceptar o no que la destrucción pueda no terminar, y qué dice de eso el contrato público de `setup` y `receive`.

## Política de testing (2026-12-24): Q-X-102, propuesta

**Q-X-102.** Pendiente del Owner: permitir subprocesos en tests unitarios que vigilan fallos que terminan el proceso (hallazgo mi-4 de la revisión de #911). Mientras no se apruebe, `docs/testing-policy.md` rige sin cambios. Alternativas en `classic-foundation.decisions.tsv`.

Texto normativo en español: `docs/testing-policy.md`, al final de la sección 2; la pregunta 1 de la sección 1, la lista de la sección 8 y "Capas de test" de `AGENTS.md` remiten a él. Equivalente en inglés, para la ratificación:

**Exception: child processes in unit tests.** A unit test may run its scenario in a child process of the same test binary only for one of these cases:

1. stack overflow;
2. double panic;
3. a failure while destroying thread-locals that `catch_unwind` cannot observe;
4. a specific, stated failure that may keep the scenario from ever ending and that an ordinary in-process test cannot safely bound and observe;
5. the regression tests of the helper that runs such children.

Below, a *scenario child* is a process started by a unit test, directly or through a helper, to run its scenario; a *regression process* is one that the helper's own regression tests start to test the helper. A process those tests spawn directly, without the helper's run, is only a regression process; one they start through the helper's own run is both and meets the scenario-child rules. Where this text has the helper act on a scenario child, a test that starts one directly does it itself.

All of these hold:

- **Stated reason.** The test or its helper says what it isolates.
- **Deterministic selection.** The parent passes the exact test name. Environment variables only select the role of the process, are set only on the child and carry no data or expected result. A scenario child that does not find the test fails the parent.
- **Explicit completion.** A scenario child exits with a dedicated code, distinct from 0 and from libtest's codes, only if its scenario ran to the end. The parent requires that exact code. The helper's own regression tests may instead require libtest success with exactly one test passed, or end the child.
- **Execution deadline.** A scenario child has one explicit, absolute deadline, counted from a successful spawn. It covers the closing of the child's standard output, the closing of its standard error when captured, and its exit; waiting on one does not restart the time for another. Process creation and scheduler delays are outside the measured time. A regression process spawned directly, without the helper's run, is governed by its explicit observer and cleanup deadlines.
- **Cleanup grace.** A separate, explicit and bounded period covers killing, reaping and, on the normal path, draining the remaining output. A child not reaped within it is reported and fails the test. The defensive cleanup on drop never panics and may take a second such period after a failed one, so the declared waiting budget of a helper run is at most the execution limit plus two cleanup periods, subject to the operating system and the scheduler. Termination and reaping are not guaranteed when the operating system cannot complete them.
- **Timeout is a failure.** Exhausting a deadline fails the test, is never a reason to retry, and is an expected result only in the helper's own regression tests.
- **Machine-readable timeout.** The helper, when a run exhausts its execution deadline, and its observer, when it exhausts its own, print the exact line `RAKKA_TEST_INFRA_CHILD_TIMEOUT` through the captured test output, once per such run. The scenario child never prints it. The mutation engine classifies that line as TIMEOUT, never as a kill.
- **Orphans.** The parent kills and reaps only when it returns or unwinds. A parent that ends abruptly (SIGKILL, abort, stack overflow, `process::exit`) does neither. The scenario child then ends itself when its standard input closes, which is cooperative: it needs the child not to be stopped, its watcher thread to run, and no other process to hold the write end of the pipe. A directly spawned regression process has no such lifeline: after its parent ends abruptly it depends on its own bounded execution.
- **No descendants.** A scenario starts no processes. Only the helper's regression tests may add one process level. Such a descendant may be killed and reaped by its own immediate parent; the test process does neither. Otherwise it ends only by the closing of its parent's pipe or by its own bounded scenario.

This allows no other executable, no other use of the environment, no sleep as synchronization (a short polling sleep only to supervise the life of a process), no wait without a declared bound beyond what the operating system takes to create, schedule or end a process, and no non-deterministic test. In the helper's regression tests, a bounded sleep may also produce the hang under test or place it against a deadline. The rest of the section still applies.

**Ambiguous cleanup failure.** The direct cleanup waits of the helper's own regression tests print no timeout marker, so the mutation engine can report KILLED when one of them fails. A demonstrated functional defect in ending or reaping, an infrastructure timeout and an ambiguous cleanup failure are three different things. A raw KILLED whose log contains `cleanup failed:` is not sufficient evidence of detection, and a mutant that changes ending or reaping code is necessary context, not sufficient proof. The detection is accepted only when the evidence shows the intended functional failure and tells it apart from an exhausted infrastructure deadline; otherwise the certification assessment records it as UNRESOLVED. UNRESOLVED is an outcome of that assessment, not a result of the mutation engine: the raw engine result is kept, and the detection does not count toward successful mutation certification.

**Transitional exception (closed).** These eleven unit tests of the `rakka-actor` package, which predate this exception, keep their existing form until a separate task migrates them. Two are in `examples/classic-parity/structures_cases.rs` and run in the `recorded_pekko` test target; the four `classic_failure_chains` ones are in `tests/`:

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

It applies to those eleven tests only. It does not authorize another test to use their mechanisms, does not extend to further tests and does not add a sixth permanent case to the list above. New tests comply with this exception as written above.
