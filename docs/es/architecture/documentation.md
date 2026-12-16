# STR-001.B/C — Arquitectura documental
Estado: propuesta de implementación de los requisitos bilingües y Archify autorizados por el Owner.

## DOC-01 — Paridad
docs/en y docs/es tienen igual autoridad, rutas relativas e IDs estables equivalentes. Actualizar ambos en el mismo PR; revisar equivalencia semántica. Inventarios, decisiones y evidencias estructuradas compartidas mantienen una única fuente.

## DOC-02 — Migración
Mantener rutas existentes intactas. AGENTS.md, docs/decisions.md, docs/testing-policy.md, docs/upstream.md y tools/package/generate.py y check.py referencian estructuras existentes. Inventariar todos los consumidores antes de mover archivos. Los registros generados no se editan manualmente. Resolver conflictos con el Owner.

## DOC-03 — Validación
`tools/architecture/check_bilingual.py` falla ante archivos sin par; diferencias de identificadores, estructura (títulos, listas, filas de tabla), enlaces o contenido de modelos que no sea texto traducido; enlaces relativos rotos; decisiones ausentes del registro; ids de modelo duplicados o colgantes; locale, ruta de salida o id de modelo erróneos. No demuestra equivalencia semántica: la revisión de la traducción sigue siendo obligatoria. No forma parte de ningún gate existente.

## DOC-04 — Archify
Fijado en `tools/architecture/archify.lock.json`: [Archify](https://github.com/tt-a1i/archify) 3.3.5, commit del tag `9045d28304f325409b5170198633bb653fc203b9`, Apache-2.0 (contribuciones anteriores MIT, ver su NOTICE), SHA-256 del artefacto del release y SHA-256 de cada página generada. Sitio oficial: [archify.si](https://archify.si/). Requiere Node >=18; verificado con Node 26.13.1. Esquema: architecture, `schema_version` 1. Los locales `en` y `es` vienen incluidos.

Las fuentes son un modelo por idioma en `docs/shared/architecture/models`; el validador los mantiene idénticos salvo el texto traducido. Las páginas se escriben en `docs/shared/architecture/generated`, git las ignora y nunca se editan a mano. ARC-001 es propuesto, no implementado; ARC-002 describe los módulos públicos en el commit `830d7d573b91ff70462cd0b9b4e35a8e2d1ba91f` y omite el módulo oculto `io`. El diagnóstico de Archify es consultivo hasta su verificación independiente.

## DOC-05 — Comandos
Ejecutar desde la raíz del repositorio; para certificar, fuera de sesiones de IA. `ARCHIFY_DIR` es cualquier directorio fuera del repositorio.

```sh
gh release download v3.3.5 -R tt-a1i/archify -p archify.zip -D "$ARCHIFY_DIR"
python3.12 -I -m unittest discover -s tools/architecture/tests
python3.12 -I tools/architecture/check_bilingual.py
python3.12 -I tools/architecture/generate.py --archive "$ARCHIFY_DIR/archify.zip"
python3.12 -I tools/package/check.py
```

Tras un cambio intencional de un modelo, `generate.py` falla e imprime los nuevos hashes; copiarlos al lock en el mismo PR.

## DOC-06 — Aceptación
Pendiente: ratificación del Owner, resolución del conflicto de hitos de la [visión](../vision/vision.md), revisión independiente y certificación documental. El [plan de migración](migration.md) todavía no mueve nada.
