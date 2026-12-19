# STR-001.A — Strategic vision
Status: accepted by the Owner on 2026-12-16 (Q-X-35 to Q-X-42); M1 redefined on 2026-12-19 (Q-X-71, proposed until the Owner writes its row).

## North Star
Rakka is a Rust-native distributed execution platform for applications, durable workflows and AI agents. The immediate priority is to unblock Syntegrity Platform. The Apache Pekko 2.0.0 migration remains in scope.

## Milestones (Q-X-36)
| ID | Outcome |
|---|---|
| M0 | Certified baseline; evidence reused only for the exact SHA and tree and only if it satisfies the current certification policy (Q-X-41) |
| M0.1 | STR-001 to STR-006: strategic architecture and planning; each is opened with Owner authorization (Q-X-42) |
| M1 | Syntegrity Platform Ready: a distributed application runtime that can sustain Syntegrity Platform, with Typed mandatory and Syntegrity's primary API; completing Classic is not required before starting Typed (Q-X-37, Q-X-71). Scope, dependency closure and acceptance criteria are not yet ratified |
| M2 | Syntegrity production ready; distribution only if that requires it (Q-X-39); reconciliation with M1 pending |
| M3 | Full migration: every Apache Pekko 2.0.0 module inventoried; adaptations and exclusions need evidence and Owner authorization (Q-X-38) |
| M4 | Distributed execution platform: durable workflows, agents, workers, server, operational tooling |

M1 is the critical path to unblock Syntegrity Platform. M3 is the full Pekko migration. M3 and M4 need not be sequential.

## Accepted and proposed
Accepted: the direction, the milestones and their order. Proposed, not implemented: the M4 capabilities, their designs, and HTTP, gRPC, MCP, A2A and polyglot worker adapters.

[Platform Ready](../../platform-ready.md) keeps its earlier milestones as history, cited as PR-M0 to PR-M5.

## Scope
Pekko defines observable semantics. Tokio is a candidate for async infrastructure and is not ratified: the choice waits for ADX-001. Temporal is an architectural reference for durable execution. The platform is embeddable first. Agentic Native is the ratified direction of platform evolution (Q-X-35); it is not a sixth principle.

## Governance
See [principles](../architecture/principles.md), [documentation](../architecture/documentation.md), [existing decisions](../../decisions.md) and [STR-001](https://github.com/getsyntegrity/rakka/issues/746).
