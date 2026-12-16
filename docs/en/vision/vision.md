# STR-001.A — Strategic vision
Status: proposed; Owner ratification and independent review required.

## North Star
Rakka is a Rust-native distributed execution platform for applications, durable workflows and AI agents. The immediate objective is to unblock Syntegrity development. The existing Pekko actor migration remains in scope.

## Milestones
| ID | Outcome |
|---|---|
| M0 | Certified baseline; reconcile local evidence |
| M0.1 | Architecture, experiments, dependency closure and backlog reconciliation |
| M1 | Typed actors, persistence, recovery, CQRS, projections and local durable entities; certified vertical application |
| M2 | Production readiness: workload-specific distribution, sharding, security, recovery and operations |
| M3 | Full Pekko migration with explicitly authorized adaptations |
| M4 | Durable workflows, agents, workers, server and operational tooling |

M3 and M4 need not be sequential. Validate M1 against actual Syntegrity requirements, including earlier distribution if needed. No parallel implementation is authorized.

## Open conflict with ratified milestones
[Platform Ready](../../platform-ready.md) already ratifies M0 to M5, DEV-W, DEV-CQRS, PROD-1, SCALE and TYPED. Its M1 to M4 do not mean the same as the milestones above, and D-PR-3 orders Classic first and Typed later. Until the Owner decides, the ratified definitions remain in force and this table is a proposal that supersedes nothing.

## Scope
Pekko defines observable semantics; Tokio is an async infrastructure candidate; Temporal informs durable execution. The platform is embeddable first. HTTP, gRPC, MCP, A2A and polyglot workers are future adapters, not M1 prerequisites by default.

## Governance
See [principles](../architecture/principles.md), [documentation](../architecture/documentation.md), [existing decisions](../../decisions.md) and [STR-001](https://github.com/getsyntegrity/rakka/issues/746).
