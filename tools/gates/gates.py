#!/usr/bin/env python3
"""Tiered gate runner: FAST (inner loop), PR (the mandatory per-slice gates), MILESTONE (PR + fuzzers).

  python3.12 tools/gates/gates.py fast|pr|milestone [--no-reuse] [--list]

Mutation testing is not a gate here: it is the directed, temporary campaign of scripts/mutate (skills/incremental-mutation-testing).

Two rules, neither of which weakens a gate:
  * Evidence reuse by content: a gate that already passed is not re-run only when the git tree ids of every path it reads,
    its exact command and the toolchain version are identical and those paths have no uncommitted edits (see `evidence_key`).
  * Output discipline: every gate writes its full output to .gates/logs/ and the console gets one line per gate
    (plus a bounded tail when it fails). Never paste a whole log into an LLM context: read the file with grep/tail.

Derived-from: none (project tooling, Apache-2.0).
"""
import collections, dataclasses, hashlib, json, os, subprocess, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
GATES_DIR = os.path.join(ROOT, ".gates")
MAX_FAILURE_CHARS = 2000
PY = "python3.12"


def evidence_key(command, input_trees, toolchain, dirty_inputs):
    """Cache key of a passing gate, or None when evidence must not be reused (uncommitted edits in the inputs)."""
    if dirty_inputs:
        return None
    payload = json.dumps({"command": command, "inputs": input_trees, "toolchain": toolchain}, sort_keys=True)
    return hashlib.sha256(payload.encode()).hexdigest()


def summary_line(tier, problems, gate_count, head):
    """`problems` = [(gate name, verdict label)] of the gates that did not pass."""
    outcome = ", ".join(f"{label} {name}" for name, label in problems) if problems else "all gates passed"
    return f"{tier.upper()}: {outcome} ({gate_count} gates, HEAD {head})"


def verdict_line(name, exit_code, seconds, reused, log_path, log_text):
    if exit_code == 0:
        return f"PASS {name} (reused evidence) log={log_path}" if reused else f"PASS {name} ({seconds:.0f}s) log={log_path}"
    tail = "\n".join(log_text.splitlines()[-20:])[-MAX_FAILURE_CHARS:]
    return f"FAIL {name} exit={exit_code} ({seconds:.0f}s) log={log_path}\n{tail}"


@dataclasses.dataclass(frozen=True)
class Gate:
    name: str
    command: list
    inputs: tuple            # repo paths whose git tree ids key the evidence
    regenerates: tuple = ()  # tracked files this gate rewrites on every run: not "uncommitted edits" of its own inputs
    reusable: bool = True    # False: depends on tool versions outside the evidence key, so it runs every time


# A gate declares EVERY repository path it reads: evidence is reused only while none of them changed.
RUST_INPUTS = ("crates", "src", "Cargo.toml", "Cargo.lock")                  # src: the root package of the workspace
# compiling and running the test targets also reads cases/ (include_str! of cases/oracle-only; tests/recorded_pekko.rs) and the recordings
RUST_TARGET_INPUTS = RUST_INPUTS + ("cases", "rust/app-cases")
ORACLE_INPUTS = RUST_INPUTS + ("cases", "tools/parity", "oracle")           # what the differential fuzzers read
PARITY_INPUTS = ORACLE_INPUTS + ("rust/app-cases",)                          # plus the recordings the replay compares against
# what the Python tests of the tools read: the tools, and the package, corpus and sources they check
PYTHON_TEST_INPUTS = PARITY_INPUTS + ("tools", "docs", "README.md", "AGENTS.md", "scripts", "upstream/pekko", ".gitignore")
# The replay rewrites this report on every run: it is an output, never an uncommitted edit of an input.
REPLAY_REGENERATED = ("rust/app-cases/replay-report.md",)
FUZZ_COUNTS = [("fuzz_diff.py", 100000), ("fuzz_scenarios.py", 1500), ("fuzz_tell.py", 1000), ("fuzz_hier.py", 1000)]


def tier_gates(tier):
    def cargo_target_gate(name, command, extra_inputs=()):
        return Gate(name, command, RUST_TARGET_INPUTS + extra_inputs, regenerates=REPLAY_REGENERATED)

    fast = [
        Gate("fmt", ["cargo", "fmt", "--all", "--check"], RUST_INPUTS),
        Gate("package-check", [PY, "tools/package/check.py"], ("docs", "tools", "crates", "oracle", "upstream/pekko", "README.md", "AGENTS.md")),
        cargo_target_gate("unit-tests", ["cargo", "test", "--workspace", "--lib"]),
    ]
    pr_extra = [
        cargo_target_gate("clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]),
        cargo_target_gate("test", ["cargo", "test", "--workspace"]),
        Gate("deny", ["cargo", "deny", "check", "licenses"], RUST_INPUTS + ("deny.toml",)),
        # runs every time: it depends on the python and rust-anything versions, which are not part of the evidence key
        Gate("python-tests", [PY, "tools/gates/python_tests.py"], PYTHON_TEST_INPUTS, regenerates=REPLAY_REGENERATED, reusable=False),
        cargo_target_gate("coverage", ["tools/parity/coverage.sh"], ("tools/parity/coverage.sh",)),
        Gate("replay", ["tools/gates/replay.sh"], PARITY_INPUTS + ("tools/gates/replay.sh",), regenerates=REPLAY_REGENERATED),
    ]
    if tier == "fast":
        return fast
    if tier == "pr":
        return fast + pr_extra
    fuzz = [Gate("fuzz-" + s[5:-3], [PY, "-u", f"tools/parity/{s}", "--count", str(n), "--seed", str(seed)], ORACLE_INPUTS)
            for s, n in FUZZ_COUNTS for seed in (1, 2, 3)]
    return fast + pr_extra + fuzz


def git_raw(*args, repo=ROOT):
    """git stdout, unstripped (NUL-separated output must stay intact); a failing git command is a usage error, never an empty answer."""
    result = subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True)
    if result.returncode != 0:
        raise UsageError(f"git {' '.join(args)} failed: {result.stderr.strip()[:200]}")
    return result.stdout


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


class UsageError(Exception):
    pass


def status_pathspecs(input_paths, regenerates):
    """Pathspecs of the dirty check: the gate's existing inputs minus the files it rewrites itself; None when there is nothing to check
    (an empty list would make git look at the whole repository)."""
    if not input_paths:
        return None
    return [*input_paths, *(":(exclude)" + path for path in regenerates)]


TIERS = ("fast", "pr", "milestone")


def parse_arguments(argv):
    """-> dict(tier, no_reuse, list). `--base REF` is still accepted from callers and ignored: no gate selects by diff."""
    if "--base" in argv:
        position = argv.index("--base")
        if position + 1 >= len(argv) or argv[position + 1].startswith("--"):
            raise UsageError("--base needs a ref")
        argv = argv[:position] + argv[position + 2:]
    positionals = [token for token in argv if not token.startswith("--")]
    if len(positionals) != 1 or positionals[0] not in TIERS:
        raise UsageError("expected exactly one tier: fast, pr or milestone")
    return {"tier": positionals[0], "no_reuse": "--no-reuse" in argv, "list": "--list" in argv}


InputState = collections.namedtuple("InputState", "trees dirty fingerprint")
_CONTENT_DIGEST_CACHE = {}


def submodule_digest(directory):
    """A pinned submodule is listed as one directory: its checked-out commit and local changes, or its absence."""
    if not os.path.exists(os.path.join(directory, ".git")):
        return "not checked out"
    state = "".join(git_raw(*arguments, repo=directory) for arguments in (("rev-parse", "HEAD"), ("status", "--porcelain"), ("diff", "HEAD")))
    return hashlib.sha256(state.encode()).hexdigest()


def is_unchecked_out_submodule(path):
    """git calls an empty submodule clean, but a gate that reads it would not see the pinned content."""
    entry = git("ls-files", "--stage", "--", path)
    return entry.startswith("160000 ") and entry.endswith("\t" + path) and not os.path.exists(os.path.join(ROOT, path, ".git"))


def file_content_digest(path):
    """sha256 of a file's content ('absent' when it does not exist); a file untouched for 2 s is re-read only when its stat changes."""
    if os.path.isdir(path):
        return submodule_digest(path)
    try:
        status = os.stat(path)
    except OSError:
        return "absent"
    settled = time.time() - status.st_mtime > 2
    cache_key = (path, status.st_mtime_ns, status.st_size, status.st_ino)
    if settled and cache_key in _CONTENT_DIGEST_CACHE:
        return _CONTENT_DIGEST_CACHE[cache_key]
    with open(path, "rb") as content_file:
        digest = hashlib.sha256(content_file.read()).hexdigest()
    if settled:
        _CONTENT_DIGEST_CACHE[cache_key] = digest
    return digest


def inputs_fingerprint(paths, regenerates=()):
    """The effective state of a gate's inputs, local changes included: which declared paths exist, which files are under them (tracked or
    untracked, not ignored; a tracked file deleted from the working tree is listed and read as absent) and the content of each, minus the files
    the gate itself regenerates. Appearance, removal, rename and any edit of an input change it, whether or not the tree was already dirty."""
    digest = hashlib.sha256()
    for path in paths:
        digest.update(f"declared:{path}:{os.path.exists(os.path.join(ROOT, path))};".encode())
    listing = git_raw("ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *paths, repo=ROOT)
    for name in sorted({entry for entry in listing.split("\0") if entry}):
        if not is_regenerated(name, regenerates):
            digest.update(f"{name}:{file_content_digest(os.path.join(ROOT, name))};".encode())
    return digest.hexdigest()


def input_state(paths, regenerates=()):
    """-> InputState(trees, dirty, fingerprint): the HEAD tree id of each existing input ('untracked' for one HEAD does not have), whether the
    inputs have uncommitted changes (the evidence of a gate is reused only for clean inputs), and the fingerprint of their effective content."""
    trees = {}
    for path in paths:
        if os.path.exists(os.path.join(ROOT, path)):
            try:
                trees[path] = git("rev-parse", f"HEAD:{path}")
            except subprocess.CalledProcessError:
                trees[path] = "untracked"
    pathspecs = status_pathspecs(list(trees), regenerates)
    dirty = bool(pathspecs) and bool(git("status", "--porcelain", "--untracked-files=normal", "--", *pathspecs))
    dirty = dirty or any(is_unchecked_out_submodule(path) for path in trees)
    return InputState(trees, dirty, inputs_fingerprint(paths, regenerates))


def run_gate(gate, toolchain, reuse, head):
    log_dir = os.path.join(GATES_DIR, "logs", head)
    os.makedirs(log_dir, exist_ok=True)
    log_path = os.path.relpath(os.path.join(log_dir, gate.name + ".log"), ROOT)
    state_before = input_state(gate.inputs, gate.regenerates)
    trees, dirty = state_before[0], state_before[1]
    key = evidence_key(gate.command, trees, toolchain, dirty) if gate.reusable else None
    evidence = os.path.join(GATES_DIR, "evidence", f"{gate.name}-{key}.json") if key else None
    if reuse and evidence and os.path.exists(evidence):
        with open(evidence) as evidence_file:
            recorded_log = json.load(evidence_file)["log"]
        return verdict_line(gate.name, 0, 0.0, True, recorded_log, ""), 0, "PASS"
    started = time.time()
    with open(os.path.join(ROOT, log_path), "w") as log:
        code = subprocess.run(gate.command, cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT).returncode
    seconds = time.time() - started
    text = ""
    if code:
        with open(os.path.join(ROOT, log_path)) as log_file:
            text = log_file.read()
    if code == 0 and input_state(gate.inputs, gate.regenerates) != state_before:
        # HEAD moved or the inputs were edited while the gate ran: what it proved describes a state that no longer exists, so it is neither
        # recorded as evidence nor reported as a pass
        return (f"INPUTS_CHANGED {gate.name}: its inputs changed while it ran; the result is not recorded (log={log_path})", 1, "INPUTS_CHANGED")
    if code == 0 and evidence:
        os.makedirs(os.path.dirname(evidence), exist_ok=True)
        with open(evidence, "w") as evidence_file:
            json.dump({"gate": gate.name, "command": gate.command, "head": head, "inputs": trees, "log": log_path, "seconds": seconds}, evidence_file)
    return verdict_line(gate.name, code, seconds, False, log_path, text), code, "FAIL" if code else "PASS"


def is_regenerated(path, regenerated):
    return any(path == entry or path.startswith(entry.rstrip("/") + "/") for entry in regenerated)


def main(argv):
    try:
        parsed = parse_arguments(argv)
    except UsageError as problem:
        print(f"refused: {problem}")
        return 2
    tier = parsed["tier"]
    gates = tier_gates(tier)
    if parsed["list"]:
        for g in gates:
            print(g.name, " ".join(g.command))
        return 0
    toolchain = subprocess.run(["rustc", "-V"], capture_output=True, text=True).stdout.strip()
    head = git("rev-parse", "--short=12", "HEAD")
    failed = []
    for g in gates:
        line, code, label = run_gate(g, toolchain, not parsed["no_reuse"], head)
        print(line, flush=True)
        if code:
            failed.append((g.name, label))
    print(summary_line(tier, failed, len(gates), head))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
