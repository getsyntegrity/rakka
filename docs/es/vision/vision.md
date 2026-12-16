# STR-001.A — Visión estratégica
Estado: propuesta; requiere ratificación del Owner y revisión independiente.

## Visión
Rakka es una plataforma de ejecución distribuida nativa de Rust para aplicaciones, workflows durables y agentes de IA. El objetivo inmediato es destrabar el desarrollo de Syntegrity. La migración existente de actores Pekko permanece en alcance.

## Hitos
| ID | Resultado |
|---|---|
| M0 | Baseline certificada; reconciliar evidencia local |
| M0.1 | Arquitectura, experimentos, cierre de dependencias y reconciliación del backlog |
| M1 | Actores Typed, persistencia, recuperación, CQRS, proyecciones y entidades durables locales; aplicación vertical certificada |
| M2 | Preparación productiva: distribución, sharding, seguridad, recuperación y operación según la carga |
| M3 | Migración completa de Pekko con adaptaciones explícitamente autorizadas |
| M4 | Workflows durables, agentes, workers, servidor y herramientas operacionales |

M3 y M4 no necesitan ser secuenciales. Validar M1 contra los requisitos reales de Syntegrity, incluyendo distribución anticipada si es necesaria. No se autoriza implementación paralela.

## Conflicto abierto con los hitos ratificados
[Platform Ready](../../platform-ready.md) ya ratifica M0 a M5, DEV-W, DEV-CQRS, PROD-1, SCALE y TYPED. Sus M1 a M4 no significan lo mismo que los hitos de arriba, y D-PR-3 ordena Classic primero y Typed después. Hasta que el Owner decida, siguen vigentes las definiciones ratificadas y esta tabla es una propuesta que no sustituye nada.

## Alcance
Pekko define la semántica observable; Tokio es candidato de infraestructura async; Temporal orienta la ejecución durable. La plataforma es primero embebible. HTTP, gRPC, MCP, A2A y workers políglotas son adaptadores futuros, no prerrequisitos de M1 por defecto.

## Gobernanza
Ver [principios](../architecture/principles.md), [documentación](../architecture/documentation.md), [decisiones existentes](../../decisions.md) y [STR-001](https://github.com/getsyntegrity/rakka/issues/746).
