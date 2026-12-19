# STR-001.A — Visión estratégica
Estado: aceptada por el Owner el 2026-12-16 (Q-X-35 a Q-X-42); M1 redefinido el 2026-12-19 (Q-X-71, propuesta hasta que el Owner escriba su fila).

## Norte
Rakka es una plataforma de ejecución distribuida nativa de Rust para aplicaciones, workflows durables y agentes de IA. La prioridad inmediata es destrabar Syntegrity Platform. La migración de Apache Pekko 2.0.0 permanece en alcance.

## Hitos (Q-X-36)
| ID | Resultado |
|---|---|
| M0 | Línea base certificada; la evidencia sólo se reutiliza para el SHA y árbol exactos y sólo si satisface la política de certificación vigente (Q-X-41) |
| M0.1 | STR-001 a STR-006: arquitectura estratégica y planificación; cada uno se abre con autorización del Owner (Q-X-42) |
| M1 | Syntegrity Platform Ready: un runtime de aplicaciones distribuido capaz de sostener Syntegrity Platform, con Typed obligatorio y como API principal de Syntegrity; no se requiere completar Classic antes de comenzar Typed (Q-X-37, Q-X-71). El alcance, el cierre de dependencias y los criterios de aceptación aún no están ratificados |
| M2 | Listo para la producción de Syntegrity; distribución sólo si eso la exige (Q-X-39); conciliación con M1 pendiente |
| M3 | Migración completa: cada módulo de Apache Pekko 2.0.0 inventariado; adaptaciones y exclusiones requieren evidencia y autorización del Owner (Q-X-38) |
| M4 | Plataforma de ejecución distribuida: workflows durables, agentes, workers, servidor, herramientas operativas |

M1 es la ruta crítica para destrabar Syntegrity Platform. M3 es la migración completa de Pekko. M3 y M4 no necesitan ser secuenciales.

## Aceptado y propuesto
Aceptado: la dirección, los hitos y su orden. Propuesto, no implementado: las capacidades de M4, sus diseños y los adaptadores HTTP, gRPC, MCP, A2A y de workers políglotas.

[Platform Ready](../../platform-ready.md) conserva sus hitos anteriores como historial, citados como PR-M0 a PR-M5.

## Alcance
Pekko define la semántica observable. Tokio es candidato de infraestructura async y no está ratificado: la elección espera ADX-001. Temporal es referencia arquitectónica para la ejecución durable. La plataforma es primero embebible. Agentic Native es la dirección ratificada de evolución de la plataforma (Q-X-35); no es un sexto principio.

## Gobernanza
Ver [principios](../architecture/principles.md), [documentación](../architecture/documentation.md), [decisiones existentes](../../decisions.md) y [STR-001](https://github.com/getsyntegrity/rakka/issues/746).
