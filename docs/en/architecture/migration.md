# STR-001.B — Documentation inventory and migration plan
Status: waves 2 and 3 are proposed; this plan moves, translates or deletes no existing file.

Counts are tracked files at commit `636134eee1dff9a25a67a9f37ce29c2464ae8354`. Regenerate the list with `git ls-tree -r --name-only 636134ee -- docs odd skills rust .claude README.md AGENTS.md`.

## Inventory
| Paths | Files | Kind | Treatment |
|---|---|---|---|
| `AGENTS.md` | 1 | Owner-reserved rules | Only the Owner changes it |
| `README.md`, `skills/`, `.claude/` | 6 | Entry point and agent skills | Stay; translate README in wave 2 |
| `docs/testing-policy.md`, `docs/upstream.md`, `docs/adr/`, `docs/platform-ready.md` | 4 | Hand-written normative | Wave 2 |
| `docs/inventory/pekko-2.0.0-reanchor.md`, `docs/inventory/README.md` | 2 | Hand-written reference | Wave 2 |
| `docs/decisions.md`, `docs/progress.md`, `docs/implementation-order.md`, `docs/inventory/actor-classic.md`, `docs/inventory/actor-typed.md` | 5 | Generated or checked by `tools/package` | Wave 3 |
| `docs/inventory/contracts/`, `docs/superpowers/` | 66 | Contracts, plans and generated specs | Wave 3 |
| `docs/unit-plan.md`, `docs/unit-decisions.md`, `docs/cycles.md`, `docs/owner-batch-02.md`, `docs/research/` | 8 | Working records | Translate only when next modified |
| `docsold/owner-batch-01.md`, `docsold/owner-decision-package.md`, `docsold/proposals/` | 12 | Historical records | Moved by DOC-000.S1 and S2; never edited or translated |
| `docs/evidence/`, `odd/`, `rust/` | 15804 | Historical evidence | Single source, never translated |
| `docs/legal/` | 8 | Provenance, cited by crate headers | Stays |
| `docs/decisions/`, `docs/contract-map.tsv`, `docs/unit-rows.tsv`, `docs/inventory/actor-classic.tsv`, `docs/inventory/actor-typed.tsv`, `docs/inventory/compared-areas.txt` | 9 | Machine-readable data | Single source, never translated |
| `docs/shared/` | 4 | Archify models | One per language, already in place |

## Consumers of existing paths
| Consumer | Depends on |
|---|---|
| `tools/package/` | Inventory, contracts, decisions, plans, progress and legal paths |
| `tools/parity/`, `tools/perf/`, `tools/gates/` | Inventory and evidence paths |
| `crates/`, `oracle/`, `cases/`, `deny.toml` | Citations of contracts, decisions, evidence and cleanroom specs |
| `AGENTS.md`, `skills/`, `.claude/` | Testing policy, upstream, decisions and inventory |

Before moving a path, find every consumer: `git grep -n "<path>"`.

## Waves
- Wave 1 (STR-001): new bilingual documents are born under `docs/en` and `docs/es`.
- Wave 2: move each hand-written document to `docs/en/<path>` and `docs/es/<path>` without the leading `docs/`, updating every consumer in the same PR and leaving no second editable copy. A move that needs `AGENTS.md` waits for the Owner.
- Wave 3: generated documents move only after `tools/package` produces both languages, in its own authorized task.

Waves 2 and 3 need Owner approval, a passing validator and package check, and translation review.
