# STR-001.B — Documentation inventory and migration plan
Status: proposed; no file is moved, translated or deleted by this plan.

Counts are tracked files at commit `830d7d573b91ff70462cd0b9b4e35a8e2d1ba91f`. Regenerate the list with `git ls-tree -r --name-only 830d7d57 -- docs odd skills rust .claude README.md AGENTS.md`.

## Inventory
| Paths | Files | Kind | Treatment |
|---|---|---|---|
| `AGENTS.md` | 1 | Owner-reserved rules | Stays; only the Owner changes it |
| `README.md`, `skills/`, `.claude/` | 6 | Entry point and agent skills | Stay; translate README in wave 2 |
| `docs/testing-policy.md`, `docs/upstream.md`, `docs/adr/`, `docs/platform-ready.md` | 4 | Hand-written normative | Wave 2 |
| `docs/inventory/pekko-2.0.0-reanchor.md`, `docs/inventory/README.md` | 2 | Hand-written reference | Wave 2 |
| `docs/decisions.md`, `docs/progress.md`, `docs/implementation-order.md`, `docs/inventory/actor-classic.md`, `docs/inventory/actor-typed.md` | 5 | Generated or checked by `tools/package` | Wave 3 |
| `docs/inventory/contracts/`, `docs/superpowers/` | 66 | Contracts, plans and generated specs | Wave 3 |
| `docs/unit-plan.md`, `docs/unit-decisions.md`, `docs/cycles.md`, `docs/owner-batch-01.md`, `docs/owner-batch-02.md`, `docs/owner-decision-package.md`, `docs/proposals/`, `docs/research/` | 20 | Working records | Translate only when next modified |
| `docs/evidence/`, `odd/`, `rust/` | 15804 | Historical evidence | Single source, never translated |
| `docs/legal/` | 8 | Provenance, cited by crate headers | Stays |
| `docs/decisions/`, `docs/contract-map.tsv`, `docs/unit-rows.tsv`, `docs/inventory/actor-classic.tsv`, `docs/inventory/actor-typed.tsv`, `docs/inventory/compared-areas.txt` | 9 | Machine-readable data | Single source, never translated |

## Consumers of existing paths
| Consumer | Depends on |
|---|---|
| `tools/package/check.py`, `tools/package/generate.py` | Inventory, contracts, decisions, plans, progress and legal paths |
| `tools/parity/`, `tools/perf/`, `tools/gates/` | Inventory and evidence paths |
| `crates/`, `oracle/`, `cases/`, `deny.toml` | Citations of contracts, decisions, evidence and cleanroom specs |
| `AGENTS.md`, `skills/`, `.claude/` | Testing policy, upstream, decisions and inventory |

Find every consumer of one path before moving it: `git grep -n "<path>"`.

## Waves
- Wave 1 (this change): new bilingual documents are born under `docs/en` and `docs/es`.
- Wave 2: for each hand-written document, add `docs/en/<path>` and `docs/es/<path>` without the leading `docs/`, update every consumer in the same PR and leave no second editable copy. A move that needs `AGENTS.md` waits for the Owner.
- Wave 3: generated documents move only after `tools/package` produces both languages, in its own authorized task. Generated files are never edited by hand.

Each wave needs Owner approval, passing `check_bilingual.py` and `tools/package/check.py`, and translation review.
