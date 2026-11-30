# AC-UTIL-019: revisión independiente de la API pública (resumen del informe)

Es la revisión que la fila debía. Fecha 2026-11-29, sólo lectura, sobre `a726e62e` (`crates/` y `tools/package` idénticos en
`ffadd619`). Es posterior al merge de #541, cuyo cuerpo la exigía antes de mergear; no consta en el repositorio un artefacto de una
revisión anterior.

**Veredicto:** la fila sigue `done` / `documented`. Sin hallazgos críticos, altos ni medios; ningún elemento que Pekko marque
(`@InternalApi`, `@InternalStableApi`, `@DoNotInherit`, `@ApiMayChange`, INTERNAL API) y esté portado incumple su tratamiento.

**Base y límites.** Superficie tomada de rustdoc JSON (nightly 1.102.0, con y sin `--document-hidden-items`) y del HTML;
`cargo public-api` no está instalado. `api_markers.problems` daba `[]`. Las marcas de miembros se compararon por búsqueda en los
archivos de Pekko de los tipos portados, no por lectura completa de cada archivo. No se ejecutaron gates, tests, mutantes ni el
`check.py` completo. Durante la revisión otra sesión hizo commits de documentación en el mismo worktree; no tocaron AC-UTIL-019.

| Hallazgo | Nivel | Tratamiento aplicado |
|---|---|---|
| L1: el contrato y la evidencia daban por hecha una revisión independiente sin artefacto | bajo | las dos frases citan esta revisión, su SHA y que es posterior al merge |
| L2: `check_pekko_version` y `normalize_extension_name`, propias de rakka, eran API documentada | bajo | `#[doc(hidden)]` y dos filas `hidden` |
| L3: la revisión «completa» no incluía `AddressParseError` (añadido por #543) | bajo | añadido a la fila de errores; las cifras quedan fechadas en #541 |
| L4: `BoundedBlockingQueue::with_listener`, oculto, no estaba vigilado | bajo | fila `hidden` |
| L5: la desviación declarada quedaba fuera del bloque de AC-UTIL-019 | bajo | movida antes del `---` |
| I1: la lista de marcas sin elemento público no es exhaustiva | informativo | declarado en la evidencia |
| I2: `dispatch::Terminated` tiene campos públicos (en Pekko, constructor `private[pekko]`) | informativo | ya anotado; sin cambio |
| I3: rustdoc no lista métodos de `ByteStringInputStream` ni `init`/`offer` de `NanoTimeTokenBucket` | informativo | ya anotado; sin cambio |

**Afirmaciones comprobadas y ciertas:** los 12 traits públicos documentados no corresponden a ningún tipo `@DoNotInherit`; los
`@DoNotInherit` portados son structs o enums; el único `@ApiMayChange` portado (`WallClock`) dice `May change`; los módulos de
utilidades INTERNAL API son `#[doc(hidden)]`; `Address::new` y `ProviderSelection::Custom` públicos son coherentes con Pekko; el
equivalente de `ActorPathExtractor` es privado del crate (más estrecho que Pekko); los dos avisos de rustdoc son los ya conocidos.
La lista completa de elementos revisados, por módulo, está en el informe original, que no se versiona.
