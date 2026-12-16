#!/usr/bin/env python3
"""Check bilingual document paths and Archify model topology."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

def files(root, suffix):
    return {p.relative_to(root) for p in root.rglob("*" + suffix)}

def topology(model):
    return (
        model["schema_version"], model["diagram_type"],
        sorted((n["id"], n["type"], json.dumps(n.get("sources", []), sort_keys=True))
               for n in model["components"]),
        sorted((e["id"], e["from"], e["to"]) for e in model["connections"]),
        model["meta"].get("repository"),
    )

def check(repo=ROOT):
    errors = []
    for root, suffix in [(repo / "docs", ".md"),
                         (repo / "docs/shared/architecture/models", ".json")]:
        en, es = root / "en", root / "es"
        left, right = files(en, suffix), files(es, suffix)
        if not left or left != right:
            errors.append(f"Missing or unmatched pairs: {root}: {left ^ right}")
        if suffix == ".json":
            for path in sorted(left & right):
                a, b = (json.loads((folder / path).read_text(encoding="utf-8"))
                        for folder in (en, es))
                if topology(a) != topology(b):
                    errors.append(f"Topology mismatch: {path}")
                if (a["meta"].get("locale"), b["meta"].get("locale")) != ("en", "es"):
                    errors.append(f"Locale mismatch: {path}")
    return errors

if __name__ == "__main__":
    failures = check()
    for failure in failures:
        print(failure)
    raise SystemExit(1 if failures else 0)
