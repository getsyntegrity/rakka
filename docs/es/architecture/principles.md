# STR-001.A — Principios arquitectónicos
Estado: propuesta; las decisiones aceptadas existentes siguen vigentes.

- P1 Pekko First: preservar contratos observables de Pekko 2.0.0 (Q-X-11); divergencias o exclusiones requieren autorización del Owner.
- P2 Rust nativo: preferir mecanismos idiomáticos y reutilización justificada; no traducir ciegamente mecanismos JVM.
- P3 Preservar el kernel: Typed sobre Classic (Q-X-8); sin reescritura ni extracción prematura de crates.
- P4 Tokio: candidato preferido para I/O async. El executor alternativo requiere ADX-001; preservar dispatcher, TurnPolicy y scheduler hasta que evidencia certificada justifique el cambio.
- P5 Durabilidad: distinguir eventos de dominio, historial de workflow e historial de agente. Los efectos externos requieren idempotencia o reconciliación; sin garantía general de exactly-once.
- P6 Plataforma: primero embebible; introducir fronteras cuando consumidores reales las justifiquen. Servidor, workers, consola y protocolos agénticos son capacidades posteriores.
- P7 Evidencia: comparar alternativas contra invariantes explícitas, cargas reproducibles y umbrales predefinidos; revisión independiente y decisión del Owner.
- P8 Calidad: mantener TDD/ODD, oráculo (Q-X-12), cobertura >=95% por crate, presupuestos de gates y mutantes, slices de implementación <=400 líneas y reglas de merge del Owner.

## Decisiones abiertas
| Seguimiento | Sin resolver |
|---|---|
| STR-002 | ADX de Tokio: selección del executor y propiedad del runtime |
| STR-003 | Arquitectura objetivo y adaptación JVM/Rust módulo por módulo |
| STR-004 | Fronteras de durabilidad: interfaces de persistencia y almacenamiento, modelo de ejecución de workflows |
| STR-005 | Ruta crítica: cierre exacto de dependencias M1 y umbrales de aceptación productiva |
| STR-006 | Reconciliación del backlog |

Son etiquetas para issues futuros; aquí no se abre ninguno. Este documento no autoriza implementación.

## Referencias
[Decisiones](../../decisions.md), [política de testing](../../testing-policy.md), [upstream](../../upstream.md), [visión](../vision/vision.md).
