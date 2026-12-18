# STR-001.B/C — Arquitectura documental
Estado: requisitos bilingües y de Archify aceptados (Q-X-35, Q-X-46).

## DOC-01 — Paridad
docs/en y docs/es tienen igual autoridad, rutas relativas e IDs estables equivalentes. Actualizar ambos en el mismo PR y revisar la equivalencia semántica. Inventarios, decisiones y evidencias mantienen una única fuente.

## DOC-02 — Migración
Mantener intactas las rutas existentes e inventariar sus consumidores antes de moverlas. Los registros generados no se editan a mano. Ver el [plan de migración](migration.md).

## DOC-03 — Validación
`tools/architecture/check_bilingual.py` informa: archivos sin par; diferencias de identificadores, estructura (títulos, filas de tabla, elementos de lista y su indentación) o destinos de enlaces; diferencias de modelos salvo el texto traducido y los `meta.locale` y `meta.output` de la raíz; locale, ruta de salida o id de modelo erróneos; enlaces relativos rotos en enlaces en línea y definiciones de referencia; ids Q ausentes del registro. `--strict` exige además cada directorio, documento y modelo de STR-001. No forma parte de ningún gate (Q-X-45).

Limitaciones: no demuestra equivalencia semántica. El anidamiento se compara por ancho de indentación, así que ambos idiomas deben indentar igual. No reconoce títulos subrayados, no excluye los bloques de código ni informa referencias usadas sin definición. No comprueba las anclas de los enlaces (`#...`). Sólo compara identificadores con los prefijos DOC, ADR, DEV, PROD, D-PR, ARC, ADX, STR, Q, AC, M y P; otros prefijos no están soportados. Los ids duplicados y extremos desconocidos en modelos quedan a cargo de `archify deliver`.

## DOC-04 — Archify
[Archify](https://github.com/tt-a1i/archify) 3.3.5, commit `9045d28304f325409b5170198633bb653fc203b9`, blob de `LICENSE` `d645695673349e3947e8e5ae42332d0ac3164cd7`. Es una herramienta documental, no un proyecto independiente. Apache-2.0 salvo donde un archivo, manifiesto de paquete o aviso de terceros indique otra cosa (`NOTICE`); las contribuciones MIT anteriores conservan sus términos. Requiere Node >=18 (`package.json` del release); registrar `node -v`. `tools/architecture/archify.sha256` fija el archivo del release y cada página generada. Las fuentes son un modelo por idioma en `docs/shared/architecture/models`. Git ignora las páginas de `docs/shared/architecture/generated` y nunca se editan a mano. ARC-001 es propuesto, no implementado; ARC-002 describe los módulos públicos en el commit `fdf1cb56b85c3c9b55acabb80e2f7edbdc328e3c`, sin el módulo interno oculto `io` (`#[doc(hidden)]`). ARC-003 a ARC-005 ilustran el principio de persistencia propuesto ([persistencia](persistence.md)). ARC-009 ilustra la separación aceptada entre fallos y errores de dominio, aún sin implementar ([ADR-0002](../adr/0002-native-failure-model.md)).

## DOC-05 — Comandos
Ejecutar desde la raíz del repositorio, fuera de sesiones de IA. Los comandos de Archify están en la sección Q-X-46 del [lote 02 del Owner](../../owner-batch-02.md), con la comprobación de licencia por blob de `LICENSE`.

```sh
python3.12 -I -m unittest discover -s tools/architecture/tests
python3.12 -I tools/architecture/check_bilingual.py --strict
python3.12 tools/package/check.py
```

## DOC-06 — Aceptación
Los criterios de STR-001 están en la sección STR-001 S0 del [lote 02 del Owner](../../owner-batch-02.md). Los diagramas de secuencia, despliegue y evolución pertenecen a STR-003 (Q-X-42).
