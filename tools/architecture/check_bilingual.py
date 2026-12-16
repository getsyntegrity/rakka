#!/usr/bin/env python3
"""Check that the EN and ES documents and Archify models say the same thing.

This is structural parity only; semantic equivalence still needs a human review.
By default a tree absent in both languages is skipped, so STR-001 can land in slices;
--strict is the final validation and requires every STR-001 document and model.
"""
import argparse
import json
import re
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TRANSLATED = {"title", "subtitle", "label", "sublabel", "explanation"}
STABLE_ID = re.compile(
    r"\b(?:DOC-\d+|ADR-\d+|DEV-[A-Z]+|PROD-\d+|D-PR-\d+|ARC-\d+|ADX-\d+|STR-\d+(?:\.[A-Z])?|Q-[A-Z]+-\d+|AC-[A-Z]+-\d+|M\d+(?:\.\d+)?|P\d+)\b")
LINK = re.compile(r"\]\(([^)\s]+)\)")
DOCUMENTS = ["vision/vision.md", "architecture/principles.md",
             "architecture/documentation.md", "architecture/migration.md"]
MODELS = ["arc-001.json", "arc-002.json"]


def files(root, suffix):
    return {p.relative_to(root) for p in root.rglob("*" + suffix)}


def identifiers(text):
    return sorted(Counter(STABLE_ID.findall(text)).items())


def outline(text):
    """Heading levels, list items and table rows, in order."""
    return [m.group(1) for m in re.finditer(r"(?m)^(#+|-|\d+\.|\|)(?=[ -])", text)]


def neutral(value, key=None):
    """A model with every translated string reduced to the identifiers it cites."""
    if isinstance(value, dict):
        return {k: neutral(v, k) for k, v in value.items() if k not in ("locale", "output")}
    if isinstance(value, list):
        return [neutral(item, key) for item in value]
    return identifiers(value) if key in TRANSLATED else value


def model_errors(path, locale, model):
    where = f"{locale}/{path}"
    meta = model["meta"]
    if meta.get("locale") != locale:
        yield f"Locale mismatch: {where}"
    output = f"docs/shared/architecture/generated/{locale}/{path.with_suffix('.html').as_posix()}"
    if meta.get("output") != output:
        yield f"Output mismatch: {where}: expected {output}"
    if not meta["title"].startswith(path.stem.upper() + " "):
        yield f"Title id mismatch: {where}"
    nodes = [node["id"] for node in model["components"]]
    edges = model.get("connections", [])
    for ids in (nodes, [edge["id"] for edge in edges]):
        for repeated in [i for i, count in Counter(ids).items() if count > 1]:
            yield f"Duplicate id: {where}: {repeated}"
    for edge in edges:
        if edge["from"] not in nodes or edge["to"] not in nodes:
            yield f"Unknown endpoint: {where}: {edge['id']}"


def document_errors(path, pair, texts, decisions):
    left, right = texts
    if identifiers(left) != identifiers(right):
        yield f"Identifier mismatch: {path}"
    if outline(left) != outline(right):
        yield f"Structure mismatch: {path}"
    if LINK.findall(left) != LINK.findall(right):
        yield f"Link mismatch: {path}"
    for document, text in zip(pair, texts):
        for link in LINK.findall(text):
            target = link.split("#")[0]
            if target and "://" not in target and not (document.parent / target).exists():
                yield f"Broken link: {document}: {link}"
        for decision in sorted(set(re.findall(r"\bQ-[A-Z]+-\d+\b", text)) - decisions):
            yield f"Unknown decision: {document}: {decision}"


def check(repo=ROOT, strict=False):
    errors = []
    register = (repo / "docs/decisions/register.tsv").read_text(encoding="utf-8")
    decisions = {line.split("\t")[0] for line in register.splitlines()}
    for root, suffix, required in [(repo / "docs", ".md", DOCUMENTS),
                                   (repo / "docs/shared/architecture/models", ".json", MODELS)]:
        en, es = root / "en", root / "es"
        if strict:
            errors.extend(f"Missing required file: {folder / name}"
                          for folder in (en, es) for name in required
                          if not (folder / name).is_file())
        elif not en.exists() and not es.exists():
            continue
        left, right = files(en, suffix), files(es, suffix)
        if not left or left != right:
            errors.append(f"Missing or unmatched pairs: {root}: {sorted(map(str, left ^ right))}")
        for path in sorted(left & right):
            pair = [en / path, es / path]
            texts = [document.read_text(encoding="utf-8") for document in pair]
            if suffix == ".md":
                errors.extend(document_errors(path, pair, texts, decisions))
                continue
            models = [json.loads(text) for text in texts]
            for locale, model in zip(("en", "es"), models):
                errors.extend(model_errors(path, locale, model))
            if neutral(models[0]) != neutral(models[1]):
                errors.append(f"Model mismatch: {path}")
    return errors


def main(argv=None, repo=ROOT):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--strict", action="store_true",
                        help="require every STR-001 document and model")
    failures = check(repo, parser.parse_args(argv).strict)
    for failure in failures:
        print(failure)
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
