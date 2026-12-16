# STR-001.B/C — Documentation architecture
Status: proposed implementation of Owner-approved bilingual and Archify requirements.

## DOC-01 — Parity
docs/en and docs/es have equal authority, matching relative paths and stable IDs. Update both in the same PR; review semantic equivalence. Shared machine-readable inventories, decisions and evidence remain single-source.

## DOC-02 — Migration
Keep existing paths intact. AGENTS.md, docs/decisions.md, docs/testing-policy.md, docs/upstream.md and tools/package/generate.py and check.py reference existing structures. Inventory all consumers before moving files. Generated records must not be edited manually. Resolve conflicts through the Owner.

## DOC-03 — Validation
`tools/architecture/check_bilingual.py` fails on unpaired files; differing identifiers, outline (headings, lists, table rows), links or model content other than translated text; broken relative links; decisions absent from the register; duplicate or dangling model ids; wrong locale, output path or model id. It does not prove semantic equivalence: translation review remains mandatory. It is not part of any existing gate.

## DOC-04 — Archify
Pinned in `tools/architecture/archify.lock.json`: [Archify](https://github.com/tt-a1i/archify) 3.3.5, tag commit `9045d28304f325409b5170198633bb653fc203b9`, Apache-2.0 (earlier contributions MIT, see its NOTICE), release asset SHA-256 and the SHA-256 of each generated page. Official site: [archify.si](https://archify.si/). Requires Node >=18; verified with Node 26.13.1. Schema: architecture, `schema_version` 1. Locales `en` and `es` are bundled.

Sources are one model per language under `docs/shared/architecture/models`; the validator keeps them identical except for translated text. Pages are written to `docs/shared/architecture/generated`, are ignored by git and are never edited by hand. ARC-001 is proposed, not implemented; ARC-002 describes public modules at commit `830d7d573b91ff70462cd0b9b4e35a8e2d1ba91f` and omits the hidden `io` module. Archify diagnosis is advisory until independently verified.

## DOC-05 — Commands
Run from the repository root, outside AI sessions for certification. `ARCHIFY_DIR` is any directory outside the repository.

```sh
gh release download v3.3.5 -R tt-a1i/archify -p archify.zip -D "$ARCHIFY_DIR"
python3.12 -I -m unittest discover -s tools/architecture/tests
python3.12 -I tools/architecture/check_bilingual.py
python3.12 -I tools/architecture/generate.py --archive "$ARCHIFY_DIR/archify.zip"
python3.12 -I tools/package/check.py
```

After an intended model change, `generate.py` fails and prints the new hashes; copy them into the lock file in the same PR.

## DOC-06 — Acceptance
Pending: Owner ratification, resolution of the milestone conflict in [vision](../vision/vision.md), independent review, documentary certification. The [migration plan](migration.md) moves nothing yet.
