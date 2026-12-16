# STR-001.A — Architecture principles
Status: proposed; existing accepted decisions remain binding.

- P1 Pekko First: preserve observable contracts of Pekko 2.0.0 (Q-X-11); Owner approval is required for divergence or exclusion.
- P2 Rust native: prefer idiomatic mechanisms and justified reuse; do not translate JVM mechanisms blindly.
- P3 Preserve the kernel: Typed over Classic (Q-X-8); no rewrite or premature crate extraction.
- P4 Tokio: preferred async I/O candidate. Alternative executor requires ADX-001; preserve dispatcher, TurnPolicy and scheduler until certified evidence supports change.
- P5 Durability: distinguish domain events, workflow history and agent history. External effects require idempotency or reconciliation; no blanket exactly-once claim.
- P6 Platform: embeddable first; introduce boundaries when actual consumers justify them. Server, workers, console and agent protocols are later capabilities.
- P7 Evidence: compare alternatives against explicit invariants, reproducible workloads and predeclared thresholds; independent review and Owner decision.
- P8 Quality: existing TDD/ODD, oracle (Q-X-12), coverage >=95% per crate, gate and mutation budgets, <=400-line implementation slices and Owner merge rules remain unchanged.

## Open decisions
| Follow-up | Unresolved |
|---|---|
| STR-002 | Tokio ADX: executor selection and runtime ownership |
| STR-003 | Target architecture and module-by-module JVM/Rust adaptation |
| STR-004 | Durability boundaries: persistence and storage interfaces, workflow execution model |
| STR-005 | Critical path: exact M1 dependency closure and production acceptance thresholds |
| STR-006 | Backlog reconciliation |

These are labels for future issues; none is opened here. No implementation authorization follows from this document.

## References
[Decisions](../../decisions.md), [testing policy](../../testing-policy.md), [upstream](../../upstream.md), [vision](../vision/vision.md).
