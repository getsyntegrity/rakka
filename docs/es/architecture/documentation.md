# STR-001.B/C — Arquitectura documental
Estado: propuesta de implementación de los requisitos bilingües y Archify autorizados por el Owner.

## DOC-01 — Paridad
docs/en y docs/es tienen igual autoridad, rutas relativas e IDs estables equivalentes. Actualizar ambos en el mismo PR; revisar equivalencia semántica. Inventarios, decisiones y evidencias estructuradas compartidas mantienen una única fuente.

## DOC-02 — Migración
Mantener rutas existentes intactas. AGENTS.md, docs/decisions.md, docs/testing-policy.md, docs/upstream.md y tools/package/generate.py y check.py referencian estructuras existentes. Inventariar todos los consumidores antes de mover archivos. Los registros generados no se editan manualmente. Resolver conflictos con el Owner.

## DOC-03 — Validación
Futuras comprobaciones deterministas: rutas emparejadas, IDs estables, enlaces, referencias a decisiones y consistencia de diagramas. La revisión semántica de traducciones sigue siendo obligatoria. Sin cambios de gates en este slice.

## DOC-04 — Archify
Usar https://archify.si/ y https://github.com/tt-a1i/archify. El README upstream anuncia 3.3.5, Apache-2.0 y diagramas HTML interactivos. Fijar y verificar commit de release, licencia, CLI, esquema y reproducibilidad antes de instalar. Modelo arquitectónico compartido propuesto con etiquetas EN/ES localizadas y salidas generadas bajo docs/shared/architecture. Localización nativa no verificada. Distinguir componentes actuales, propuestos y futuros. El diagnóstico es consultivo hasta su verificación independiente.

## DOC-05 — Aceptación
Este slice establece únicamente documentos emparejados. Inventario de migración, generación Archify, automatización de validación bilingüe y certificación independiente siguen pendientes. No se mueve ningún archivo existente.
