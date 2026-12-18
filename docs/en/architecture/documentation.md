# STR-001.B/C — Documentation architecture
Status: accepted bilingual and Archify requirements (Q-X-35, Q-X-46).

## DOC-01 — Parity
docs/en and docs/es have equal authority, matching relative paths and stable IDs. Update both in the same PR and review semantic equivalence. Inventories, decisions and evidence remain single-source.

## DOC-02 — Migration
Keep existing paths intact and inventory their consumers before moving them. Generated records are not edited by hand. See the [migration plan](migration.md).

## DOC-03 — Validation
`tools/architecture/check_bilingual.py` reports: unpaired files; differing identifiers, outline (headings, table rows, list items and their indentation) or link targets; model differences other than translated text and root `meta.locale` and `meta.output`; wrong locale, output path or model id; broken relative links in inline links and reference definitions; Q ids absent from the register. `--strict` also requires every STR-001 directory, document and model. It is part of no gate (Q-X-45).

Limitations: it does not prove semantic equivalence. Nesting is compared by indentation width, so both languages must indent alike. Underlined headings are not recognized, code blocks are not excluded, and a reference used without a definition is not reported. Link anchors (`#...`) are not checked. Only the DOC, ADR, DEV, PROD, D-PR, ARC, ADX, STR, Q, AC, M and P identifier prefixes are compared; other prefixes are not supported. Duplicate ids and unknown endpoints in models are left to `archify deliver`.

## DOC-04 — Archify
[Archify](https://github.com/tt-a1i/archify) 3.3.5, commit `9045d28304f325409b5170198633bb653fc203b9`, `LICENSE` blob `d645695673349e3947e8e5ae42332d0ac3164cd7`. It is a documentation tool, not an independent project. Apache-2.0 except where a file, package manifest or third-party notice specifies otherwise (`NOTICE`); earlier MIT contributions keep their terms. It requires Node >=18 (the release's `package.json`); record `node -v`. `tools/architecture/archify.sha256` pins the release archive and each generated page. Sources are one model per language under `docs/shared/architecture/models`. Pages under `docs/shared/architecture/generated` are ignored by git and never edited by hand. ARC-001 is proposed, not implemented; ARC-002 describes public modules at commit `fdf1cb56b85c3c9b55acabb80e2f7edbdc328e3c`, excluding the hidden internal `io` module (`#[doc(hidden)]`). ARC-003 to ARC-005 illustrate the proposed persistence principle ([persistence](persistence.md)). ARC-009 illustrates the accepted separation between failures and domain errors, not yet implemented ([ADR-0002](../adr/0002-native-failure-model.md)).

## DOC-05 — Commands
Run from the repository root, outside AI sessions. The Archify commands are in the Q-X-46 section of [owner batch 02](../../owner-batch-02.md), with the licence check by `LICENSE` blob.

```sh
python3.12 -I -m unittest discover -s tools/architecture/tests
python3.12 -I tools/architecture/check_bilingual.py --strict
python3.12 tools/package/check.py
```

## DOC-06 — Acceptance
STR-001 criteria are in the STR-001 S0 section of [owner batch 02](../../owner-batch-02.md). Sequence, deployment and evolution diagrams belong to STR-003 (Q-X-42).
