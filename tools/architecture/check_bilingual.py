#!/usr/bin/env python3
"""Check that the EN and ES documents and Archify models say the same thing.

This is structural parity only; semantic equivalence still needs a human review.
By default a tree absent in both languages is skipped, so STR-001 can land in slices;
--strict is the final validation and requires every STR-001 document and model.
Duplicate ids and unknown endpoints inside a model are rejected by `archify deliver`
(Q-X-46, CA-17, Archify 3.3.5), so they are not checked here.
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
DECISION = re.compile(r"\bQ-[A-Z]+-\d+\b")
DESTINATION = r"(<[^<>\n]*>|[^)\s]+)"
TITLE = r"""(?:\s+(?:"[^"\n]*"|'[^'\n]*'|\([^)\n]*\)))?"""
INLINE_LINK = re.compile(r"\]\(\s*" + DESTINATION + TITLE + r"\s*\)")
REFERENCE_LINK = re.compile(r"(?m)^ {0,3}\[(?!\^)[^\]\n]+\]:[ \t]*" + DESTINATION)
DOCUMENTS = ["vision/vision.md", "architecture/principles.md",
             "architecture/documentation.md", "architecture/migration.md"]
MODELS = ["arc-001.json", "arc-002.json"]


def files(root, suffix):
    return {p.relative_to(root) for p in root.rglob("*" + suffix)}


def identifiers(text):
    return sorted(Counter(STABLE_ID.findall(text)).items())


def outline(text):
    """Heading levels, list items with their indentation and table rows, in order."""
    # shortcut: nesting is compared by indentation width, so EN and ES must indent alike.
    found = re.finditer(r"(?m)^(#+|\||[ \t]*(?:[-*+]|\d+[.)]))(?=[ -])", text)
    # "-", "*" and "+" are the same list item.
    return [m.group(1).replace("*", "-").replace("+", "-") for m in found]


def links(text):
    """Destinations of inline links and reference definitions, without titles or angle brackets."""
    found = INLINE_LINK.findall(text) + REFERENCE_LINK.findall(text)
    return [link[1:-1] if link.startswith("<") else link for link in found]


def strings(value):
    """Every decoded string value of a model."""
    if isinstance(value, str):
        yield value
    elif isinstance(value, (dict, list)):
        for item in value.values() if isinstance(value, dict) else value:
            yield from strings(item)


def unknown_decisions(document, text, decisions):
    for decision in sorted(set(DECISION.findall(text)) - decisions):
        yield f"Unknown decision: {document}: {decision}"


def neutral(value, key=None):
    """A model with every translated string reduced to the identifiers it cites."""
    if isinstance(value, dict):
        return {k: neutral(v, k) for k, v in value.items()}
    if isinstance(value, list):
        return [neutral(item, key) for item in value]
    return identifiers(value) if key in TRANSLATED else value


def without_locale_fields(model):
    """A model without the two meta fields that must differ between languages."""
    meta = {k: v for k, v in model["meta"].items() if k not in ("locale", "output")}
    return {**model, "meta": meta}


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


def document_errors(path, pair, texts, decisions):
    left, right = texts
    if identifiers(left) != identifiers(right):
        yield f"Identifier mismatch: {path}"
    if outline(left) != outline(right):
        yield f"Structure mismatch: {path}"
    if links(left) != links(right):
        yield f"Link mismatch: {path}"
    for document, text in zip(pair, texts):
        for link in links(text):
            target = link.split("#")[0]
            if target and "://" not in target and not (document.parent / target).exists():
                yield f"Broken link: {document}: {link}"
        yield from unknown_decisions(document, text, decisions)


def check(repo=ROOT, strict=False):
    errors = []
    register = (repo / "docs/decisions/register.tsv").read_text(encoding="utf-8")
    decisions = {line.split("\t")[0] for line in register.splitlines()}
    for root, suffix, required in [(repo / "docs", ".md", DOCUMENTS),
                                   (repo / "docs/shared/architecture/models", ".json", MODELS)]:
        en, es = root / "en", root / "es"
        missing = [folder for folder in (en, es) if not folder.is_dir()]
        if strict:
            errors.extend(f"Missing directory: {folder}" for folder in missing)
            errors.extend(f"Missing required file: {folder / name}"
                          for folder in (en, es) for name in required
                          if not (folder / name).is_file())
        elif not en.exists() and not es.exists():
            continue
        left, right = files(en, suffix), files(es, suffix)
        if left != right or not left and not (strict and missing):
            errors.append(f"Missing or unmatched pairs: {root}: {sorted(map(str, left ^ right))}")
        for path in sorted(left & right):
            pair = [en / path, es / path]
            texts = [document.read_text(encoding="utf-8") for document in pair]
            if suffix == ".md":
                errors.extend(document_errors(path, pair, texts, decisions))
                continue
            models = [json.loads(text) for text in texts]
            for locale, document, model in zip(("en", "es"), pair, models):
                errors.extend(model_errors(path, locale, model))
                errors.extend(unknown_decisions(document, "\n".join(strings(model)), decisions))
            if neutral(without_locale_fields(models[0])) != neutral(without_locale_fields(models[1])):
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
