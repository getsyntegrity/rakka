#!/usr/bin/env python3
"""Render the Archify models to HTML with the pinned release and compare the locked hashes.

The archive is never downloaded here; see docs/en/architecture/documentation.md.
"""
import argparse
import hashlib
import json
import os
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOCK = Path(__file__).with_name("archify.lock.json")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_archify(repo, cli, model, output):
    subprocess.run(
        ["node", str(cli), "deliver", "architecture", str(model), str(output),
         "--repo-root", str(repo), "--no-update-notice"],
        check=True, env={**os.environ, "ARCHIFY_UPDATE_CHECK_DISABLED": "1"})


def generate(repo, archive, lock, render=run_archify):
    if sha256(archive) != lock["archive_sha256"]:
        return [f"Archive mismatch: {archive} is not the pinned release"]
    base = repo / "docs/shared/architecture"
    outputs = {}
    with tempfile.TemporaryDirectory() as unpacked:
        with zipfile.ZipFile(archive) as bundle:
            bundle.extractall(unpacked)
        cli = Path(unpacked) / "archify/bin/archify.mjs"
        for model in sorted((base / "models").rglob("*.json")):
            name = model.relative_to(base / "models").with_suffix(".html")
            output = base / "generated" / name
            output.parent.mkdir(parents=True, exist_ok=True)
            output.unlink(missing_ok=True)  # a stale file must not satisfy the hash
            render(repo, cli, model, output)
            outputs[name.as_posix()] = sha256(output)
    expected = lock["outputs"]
    return [f"Output mismatch: {name}: locked {expected.get(name)}, got {outputs.get(name)}"
            for name in sorted(outputs.keys() | expected.keys()) if outputs.get(name) != expected.get(name)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True, help="archify.zip of the pinned release")
    arguments = parser.parse_args()
    failures = generate(ROOT, arguments.archive, json.loads(LOCK.read_text(encoding="utf-8")))
    for failure in failures:
        print(failure)
    raise SystemExit(1 if failures else 0)
