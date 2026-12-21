# STR-001.A — Principios arquitectónicos
Estado: principios aceptados por el Owner (Q-X-35, Q-X-46).

- P1 Pekko First: preservar los contratos observables de Pekko 2.0.0 (Q-X-11); divergencias o exclusiones requieren aprobación del Owner.
- P2 Rust Native: preferir mecanismos idiomáticos y reutilización justificada; no traducir ciegamente mecanismos JVM.
- P3 Syntegrity First: prioridad de entrega; ordena el trabajo y nunca relaja P1.
- P4 Evidence Driven: comparar alternativas contra invariantes explícitas, cargas reproducibles y umbrales predefinidos; revisión independiente y decisión del Owner.
- P5 Operational Minimalism (Q-X-46): eliminar duplicación, no garantías; preferir CLI oficiales y la certificación existente a scripts nuevos; toda herramienta operativa nueva requiere justificación y autorización del Owner.

## Restricciones vigentes
- Typed sobre el kernel Classic (Q-X-8); sin reescritura ni extracción prematura de crates.
- Tokio es candidato, no está ratificado (ADX-001); dispatcher, TurnPolicy y scheduler se mantienen hasta que evidencia certificada justifique un cambio.
- Primero embebible; servidor, workers, consola y protocolos agénticos son capacidades posteriores.
- No cambian el TDD, el oráculo (Q-X-12), la cobertura >=95% por crate, los presupuestos de gates y mutantes, los slices <=400 líneas ni las reglas de merge del Owner.

## Trabajo futuro propuesto
Esta tabla no autoriza ninguna implementación.

| Seguimiento | Sin resolver |
|---|---|
| STR-002 | Límite del executor ratificado (Q-X-47, [ejecución](execution.md)); adoptar Tokio y la propiedad del runtime esperan ADX-001 |
| STR-003 | Arquitectura objetivo, adaptación JVM/Rust módulo por módulo (modelo de fallos aceptado, [ADR-0002](../adr/0002-native-failure-model.md)), diagramas de secuencia, despliegue y evolución |
| STR-004 | Durabilidad: eventos de dominio, historial de workflow y de agente, interfaces de almacenamiento (independencia del almacenamiento propuesta, Q-X-57, [persistencia](persistence.md); principio aceptado el 2026-12-21, alcance limitado al principio); los efectos externos requieren idempotencia o reconciliación; está prohibido prometer exactly-once de forma general |
| STR-005 | Ruta crítica: cierre exacto de M1 y umbrales de aceptación productiva |
| STR-006 | Reconciliación del backlog |

## Referencias
[Decisiones](../../decisions.md), [política de testing](../../testing-policy.md), [upstream](../../upstream.md), [visión](../vision/vision.md).
