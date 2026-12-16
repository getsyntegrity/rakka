# STR-001.B/C — Documentation architecture
Status: proposed implementation of Owner-approved bilingual and Archify requirements.

## DOC-01 — Parity
docs/en and docs/es have equal authority, matching relative paths and stable IDs. Update both in the same PR; review semantic equivalence. Shared machine-readable inventories, decisions and evidence remain single-source.

## DOC-02 — Migration
Keep existing paths intact. AGENTS.md, docs/decisions.md, docs/testing-policy.md, docs/upstream.md and tools/package/generate.py and check.py reference existing structures. Inventory all consumers before moving files. Generated records must not be edited manually. Resolve conflicts through the Owner.

## DOC-03 — Validation
Future deterministic checks: paired paths, stable IDs, links, decision references and diagram consistency. Semantic translation review remains mandatory. No gate changes in this slice.

## DOC-04 — Archify
Use https://archify.si/ and https://github.com/tt-a1i/archify. Upstream README advertises 3.3.5, Apache-2.0 and interactive HTML diagrams. Pin and verify release commit, license, CLI, schema and reproducibility before installation. Proposed shared architecture model with localized EN/ES labels and generated outputs under docs/shared/architecture. Native localization is unverified. Distinguish current, proposed and future components. Diagnosis is advisory until independently verified.

## DOC-05 — Acceptance
This slice establishes paired documents only. Migration inventory, Archify generation, bilingual validation automation and independent certification remain pending. No existing file is relocated.
