# STR-001.A — Architecture principles
Status: principles accepted by the Owner (Q-X-35, Q-X-46).

- P1 Pekko First: preserve the observable contracts of Pekko 2.0.0 (Q-X-11); divergence or exclusion needs Owner approval.
- P2 Rust Native: prefer idiomatic mechanisms and justified reuse; do not translate JVM mechanisms blindly.
- P3 Syntegrity First: delivery priority; it orders the work and never relaxes P1.
- P4 Evidence Driven: compare alternatives against explicit invariants, reproducible workloads and predeclared thresholds; independent review and Owner decision.
- P5 Operational Minimalism (Q-X-46): remove duplication, not guarantees; prefer official CLIs and existing certification over new scripts; new operational tooling needs justification and Owner authorization.

## Constraints in force
- Typed over the Classic kernel (Q-X-8); no rewrite or premature crate extraction.
- Tokio is a candidate, not ratified (ADX-001); dispatcher, TurnPolicy and scheduler stay until certified evidence supports a change.
- Embeddable first; server, workers, console and agent protocols are later capabilities.
- Existing TDD, oracle (Q-X-12), coverage >=95% per crate, gate and mutation budgets, <=400-line slices and Owner merge rules are unchanged.

## Proposed future work
No implementation is authorized by this table.

| Follow-up | Unresolved |
|---|---|
| STR-002 | Executor boundary ratified (Q-X-47, [execution](execution.md)); Tokio adoption and runtime ownership wait for ADX-001 |
| STR-003 | Target architecture, module-by-module JVM/Rust adaptation (failure model accepted, [ADR-0002](../adr/0002-native-failure-model.md)), sequence, deployment and evolution diagrams |
| STR-004 | Durability: domain events, workflow and agent history, storage interfaces (storage independence proposed, Q-X-57, [persistence](persistence.md); principle accepted on 2026-12-21, scope limited to the principle); external effects need idempotency or reconciliation; no blanket exactly-once guarantee may be claimed |
| STR-005 | Critical path: exact M1 closure and production acceptance thresholds |
| STR-006 | Backlog reconciliation |

## References
[Decisions](../../decisions.md), [testing policy](../../testing-policy.md), [upstream](../../upstream.md), [vision](../vision/vision.md).
