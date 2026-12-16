#!/usr/bin/env python3
"""The `python-tests` gate of the PR tier: the Python tests of tools/gates, tools/package, tools/parity, tools/certify and tools/architecture.

  python3.12 tools/gates/python_tests.py        (not with -I: the test modules import their neighbours from the working directory)

Each suite runs in its own process, from its own directory.

Derived-from: none (project tooling, Apache-2.0).
"""
import os, subprocess, sys

import gates

SUITES = ("tools/gates", "tools/package/tests", "tools/parity", "tools/certify", "tools/architecture/tests")


def test_modules(suite):
    return sorted(name[:-len(".py")] for name in os.listdir(os.path.join(gates.ROOT, suite))
                  if name.startswith("test_") and name.endswith(".py"))


def main():
    environment = dict(os.environ)
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    failed = []
    for suite in SUITES:
        modules = test_modules(suite)
        if not modules:      # `python -m unittest` without names would run a discovery
            print(f"FAIL {suite}: no test file")
            failed.append(suite)
            continue
        print(f"== {suite}: {len(modules)} modules", flush=True)
        if subprocess.run([sys.executable, "-m", "unittest", *modules], cwd=os.path.join(gates.ROOT, suite), env=environment).returncode != 0:
            failed.append(suite)
    print(f"FAILED suites: {', '.join(failed)}" if failed else "all suites passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
