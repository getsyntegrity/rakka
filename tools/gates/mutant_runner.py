#!/usr/bin/env python3
"""Budgeted, resumable mutant runner (MILESTONE tier).

  python3.12 tools/gates/mutant_runner.py [--base REF] [--max-mutants N] [--max-minutes M] [--authorize-full-mutants]
                                          [--no-fast-kill] [--list]

Why it exists: measured on `mailbox-queue-is-lifo`, one mutant costs 7 s of build and 132 s of replay (all ~705 recorded cases,
no early exit), i.e. ~7.5 h for the 206 mutants. This runner keeps every guarantee and bounds the cost:
  * Each mutant is its own process (`check_divergence.py <name> --skip-control`) in its own process group; cancelling the runner
    kills the whole group and leaves the results already written.
  * Results are checkpointed per mutant in .gates/mutants/ under a key of: mutant patch, a conservative fingerprint of the
    WHOLE crate (every file of crates/rakka-actor except target/, plus the root Cargo.toml and Cargo.lock), harness fingerprint (corpus,
    recordings, this runner and the other gate sources, check_divergence logic, verdict timeouts, deny.toml, cargo/rust-toolchain pins,
    oracle sources and the pinned upstream commit, build/test environment variables by hashed value), configuration and the full toolchain
    identity (rustc -vV, cargo -V, rust-anything version and executable). Files the crate includes from outside its directory are part of the
    crate state; an include that cannot be resolved changes the key. Conservative on purpose: anything uncertain invalidates. The import graph only orders the work.
    The key is re-checked before a cached DETECTED is accepted and before/after each mutant; the control must still match the state
    the verdict is issued on; otherwise INPUTS_CHANGED (error, never PASS). Only DETECTED results are reused; misses and errors are retried.
  * Each run writes its result files and logs into its own directory (.gates/mutants/runs/<stamp>-<pid>-<random>/), so two runs of the
    same mutant from one checkout never delete, overwrite or read each other's JSON; the checkpoints stay shared and atomic.
  * Order: mutants of the changed files, then their import neighbours, then the rest. The run stops at --max-mutants (default 40)
    or --max-minutes (default 30); anything not proved fresh is reported as pending and the exit code is 3 (not a pass).
  * Asking for more than the default cap needs --authorize-full-mutants.
  * The control (unmodified crate) replay runs once per crate/harness state, not once per mutant.
Exit: 0 all fresh+detected and control clean; 1 undetected mutant or control failed; 2 invalid run or refused; 3 pending mutants remain.
The last lines of the log are a <=12 line summary: read those, never the whole log.

Derived-from: none (project tooling, Apache-2.0).
"""
import ast, contextlib, fcntl, hashlib, json, os, re, shutil, signal, subprocess, sys, tempfile, time, traceback

import gates
from gates import UsageError, changed_files

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
STORE_DIR = os.path.join(ROOT, ".gates", "mutants")
DEFAULT_BASE = "origin/feat/pekko-rust-pilot-migration"
DEFAULT_MAX_MUTANTS = 40
DEFAULT_MAX_MINUTES = 30
HARNESS_VERSION = 2      # bump when the semantics of this runner change: it invalidates every stored result
PER_MUTANT_TIMEOUT = 1800
BUDGET_EXHAUSTED_EXIT = 75                 # a child's exit code: the budget ended while it waited for the replay lock (== replay_lib.EXIT_BUDGET_EXHAUSTED)
REPLAY_DEADLINE_ENV = "RAKKA_REPLAY_DEADLINE"
GENUINE_TIMEOUT_SECONDS = 600   # a mutant needs ~150 s even with the full replay: given at least this long, running out of time is a real hang
TIMED_OUT = -999
CRATE = "crates/rakka-actor/"
PY = "python3.12"


# ---------- source relationships ----------

def import_edges(root):
    """file -> set of files related to it through `use crate::a::b` or `mod x;` (undirected, one hop; `super::` is not followed)."""
    src_root = os.path.join(root, CRATE, "src")
    source_paths = [os.path.join(directory, filename) for directory, _subdirectories, filenames in os.walk(src_root)
                    for filename in filenames if filename.endswith(".rs")]
    relative_to_root = lambda path: os.path.relpath(path, root)
    edges = {relative_to_root(path): set() for path in source_paths}

    def resolve(segments):
        for prefix_length in range(len(segments), 0, -1):
            module_base = os.path.join(src_root, *segments[:prefix_length])
            for candidate in (module_base + ".rs", os.path.join(module_base, "mod.rs")):
                if relative_to_root(candidate) in edges:   # a known file, not merely a path the (case-insensitive) filesystem accepts
                    return relative_to_root(candidate)
        return None

    def link(importing_file, imported_file):
        if imported_file and importing_file != imported_file:
            edges[importing_file].add(imported_file)
            edges[imported_file].add(importing_file)

    for source_path in source_paths:
        with open(source_path, encoding="utf-8", errors="replace") as source_file:
            text = source_file.read()
        importing_file = relative_to_root(source_path)
        directory = os.path.relpath(os.path.dirname(source_path), src_root)
        parent_modules = [] if directory == "." else directory.split(os.sep)
        stem = os.path.splitext(os.path.basename(source_path))[0]
        own_module = parent_modules if stem in ("mod", "lib", "main") else parent_modules + [stem]
        for use_match in re.finditer(r"\bcrate::([A-Za-z0-9_]+(?:::[A-Za-z0-9_]+)*)", text):
            link(importing_file, resolve(use_match.group(1).split("::")))
        for module_match in re.finditer(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;", text):
            link(importing_file, resolve(own_module + [module_match.group(1)]))
    return edges


def find_stale_patterns(table, root, base=CRATE):
    """Mutants whose `old` text no longer occurs exactly once in their file: the code they target changed or disappeared.
    They are never run and never DETECTED; the run reports them as errors until they are rewritten or removed."""
    stale = []
    for name, (relative_file, old, new, _why) in table.items():
        try:
            with open(os.path.join(root, base, relative_file), encoding="utf-8") as source_file:
                occurrences = source_file.read().count(old)
        except OSError:
            occurrences = 0
        if occurrences != 1 or old == new:       # a patch that changes nothing is not a mutant either
            stale.append(name)
    return stale


def order_mutants(names, mutant_files, changed, edges):
    """[(name, 'changed'|'neighbour'|'other')], stable inside each class."""
    changed = set(changed)
    near = set().union(*(edges.get(changed_file, set()) for changed_file in changed)) if changed else set()
    def tier(name):
        mutated_file = mutant_files[name]
        return "changed" if mutated_file in changed else "neighbour" if mutated_file in near else "other"
    ranked = {"changed": 0, "neighbour": 1, "other": 2}
    return sorted(((name, tier(name)) for name in names), key=lambda pair: ranked[pair[1]])


# ---------- evidence keys and checkpoints ----------

_DIGEST_CACHE = {}


def file_digest(path):
    """sha256 of a file's content; a file that has not been touched for 2 s is re-hashed only when its stat changes (the run asks for
    the same ~6000 files before and after every mutant)."""
    try:
        status = os.stat(path)
        settled = time.time() - status.st_mtime > 2
        cache_key = (path, status.st_mtime_ns, status.st_size, status.st_ino)
        if settled and cache_key in _DIGEST_CACHE:
            return _DIGEST_CACHE[cache_key]
        with open(path, "rb") as file_to_hash:
            digest = hashlib.sha256(file_to_hash.read()).hexdigest()
        if settled:
            _DIGEST_CACHE[cache_key] = digest
        return digest
    except OSError:
        return "absent"


def crate_fingerprint(root):
    """Conservative state of everything a mutant build and replay depend on inside the repository's Rust side: every file of the crate
    (not its build directory) plus the root manifest and lock file. The import graph only orders the work; it never decides validity."""
    digest = hashlib.sha256()
    crate = os.path.join(root, CRATE)
    for directory, subdirs, names in os.walk(crate):
        subdirs[:] = sorted(d for d in subdirs if d != "target")
        for filename in sorted(names):
            path = os.path.join(directory, filename)
            digest.update(f"{os.path.relpath(path, root)}:{file_digest(path)};".encode())
    for build_input in ("Cargo.toml", "Cargo.lock"):
        digest.update(f"{build_input}:{file_digest(os.path.join(root, build_input))};".encode())
    for included in external_includes(root):
        digest.update(f"include:{included};".encode())
    return digest.hexdigest()


INCLUDE_MACRO = re.compile(r"\binclude(?:_str|_bytes)?!\s*\(")
STRING_LITERAL = r'"[^"\\]*"'
MANIFEST_DIR = r'env!\("CARGO_MANIFEST_DIR"\)'


def macro_argument(text, start):
    """The text between the parenthesis opened just before `start` and its match, or None when it never closes."""
    depth, in_string = 1, False
    for position in range(start, len(text)):
        character = text[position]
        if character == '"':
            in_string = not in_string
        elif not in_string and character == "(":
            depth += 1
        elif not in_string and character == ")":
            depth -= 1
            if depth == 0:
                return text[start:position]
    return None


def resolve_include(argument, source_file, crate_directory):
    """Path an include argument names: a plain literal (relative to the including file) or concat!(env!("CARGO_MANIFEST_DIR"), "literal", ...).
    None when it is anything else."""
    compact = re.sub(r"\s+", "", argument or "")
    plain = re.fullmatch(f"({STRING_LITERAL})", compact)
    if plain:
        return os.path.normpath(os.path.join(os.path.dirname(source_file), plain.group(1)[1:-1]))
    concatenated = re.fullmatch(r"concat!\((.*)\)", compact)
    if concatenated:
        pieces = re.findall(f'{STRING_LITERAL}|{MANIFEST_DIR}', concatenated.group(1))
        if ",".join(pieces) != concatenated.group(1).rstrip(","):
            return None
        return os.path.normpath("".join(crate_directory if piece.startswith("env!") else piece[1:-1] for piece in pieces))
    return None


def external_includes(root):
    """One entry per include!/include_str!/include_bytes! of the crate's Rust files: the content digest of the file it names, or a marker when the
    path cannot be resolved or read. Files inside the crate are hashed anyway; the ones outside (cases/, rust/app-cases/) only count through here."""
    crate_directory = os.path.normpath(os.path.join(root, CRATE))
    entries = []
    for directory, subdirs, names in os.walk(crate_directory):
        subdirs[:] = sorted(d for d in subdirs if d != "target")
        for filename in sorted(names):
            if not filename.endswith(".rs"):
                continue
            source_file = os.path.join(directory, filename)
            relative = os.path.relpath(source_file, root)
            try:
                with open(source_file, encoding="utf-8", errors="replace") as source:
                    text = source.read()
            except OSError:
                entries.append(f"{relative}:unreadable")
                continue
            for match in INCLUDE_MACRO.finditer(text):
                target = resolve_include(macro_argument(text, match.end()), source_file, crate_directory)
                if target is None:
                    entries.append(f"{relative}@{match.start()}:UNRESOLVED")
                else:
                    entries.append(f"{relative}->{os.path.relpath(target, root)}:{file_digest(target)}")
    return entries


_LOGIC_DIGEST_CACHE = {}


def divergence_logic_digest(path):
    """check_divergence.py with the MUTANTS/TOOL_MUTANTS literals emptied: adding a mutant must not invalidate the others (the patch is in each key).
    Parsing the 1500-line file is memoised by its content digest."""
    content_digest = file_digest(path)
    if content_digest not in _LOGIC_DIGEST_CACHE:
        with open(path, encoding="utf-8") as source_file:
            tree = ast.parse(source_file.read())
        for node in ast.walk(tree):
            if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id in ("MUTANTS", "TOOL_MUTANTS") for t in node.targets):
                node.value = ast.Dict(keys=[], values=[])
        _LOGIC_DIGEST_CACHE[content_digest] = hashlib.sha256(ast.unparse(tree).encode()).hexdigest()
    return _LOGIC_DIGEST_CACHE[content_digest]


def harness_fingerprint(root, environment=None):
    digest = hashlib.sha256(f"v{HARNESS_VERSION};".encode())
    roots = ["cases", "rust/app-cases", "tools/parity", "tools/gates/mutant_runner.py", "Cargo.toml", "Cargo.lock", CRATE + "Cargo.toml", CRATE + "examples"]
    for entry in roots:
        full = os.path.join(root, entry)
        paths = [full] if os.path.isfile(full) else [os.path.join(directory, filename) for directory, _subdirectories, filenames in os.walk(full)
                                                      for filename in filenames]
        for path in sorted(paths):
            name = os.path.relpath(path, root)
            if name.endswith("replay-report.md") or "__pycache__" in name or name == "tools/parity/check_divergence.py":
                continue
            digest.update(f"{name}:{file_digest(path)};".encode())
    digest.update(divergence_logic_digest(os.path.join(root, "tools/parity/check_divergence.py")).encode())
    for gate_source in gate_sources(root):
        digest.update(f"gate:{gate_source}:{file_digest(os.path.join(root, gate_source))};".encode())
    for pin in build_configuration_files(root):
        digest.update(f"pin:{pin}:{file_digest(os.path.join(root, pin))};".encode())
    for limit in verdict_limits(root):
        digest.update(f"limit:{limit};".encode())
    digest.update(f"oracle:{oracle_identity(root)};".encode())
    digest.update(f"environment:{environment_identity(os.environ if environment is None else environment, environment_prefixes(root))};".encode())
    return digest.hexdigest()


def gate_sources(root):
    """Python and shell that decide gate verdicts: tools/gates/*.py and *.sh except the tests (tools/parity, coverage.sh included, is hashed whole by the caller).
    crates/rakka-actor-typed is deliberately NOT in the key: rakka-actor does not depend on it and no mutant build or replay compiles it."""
    directory = os.path.join(root, "tools", "gates")
    if not os.path.isdir(directory):
        return []
    return [f"tools/gates/{name}" for name in sorted(os.listdir(directory)) if name.endswith((".py", ".sh")) and not name.startswith("test_")]


def build_configuration_files(root):
    """deny.toml plus any cargo configuration or toolchain pin, at the root or in the crate (none exist today; one that appears must invalidate)."""
    found = ["deny.toml"]   # absent digests as "absent": still a state
    for base in ("", CRATE):
        directory = os.path.join(root, base)
        if os.path.isdir(directory):
            found.extend(base + name for name in sorted(os.listdir(directory)) if name.startswith("rust-toolchain"))
        cargo_directory = os.path.join(directory, ".cargo")
        if os.path.isdir(cargo_directory):
            found.extend(base + ".cargo/" + name for name in sorted(os.listdir(cargo_directory)) if name.startswith("config"))
    return found


LIMIT_NAME = re.compile(r"TIMEOUT|RUNS|LIMIT|DEADLINE|SECONDS|ATTEMPTS|RETRIES")


def verdict_limits(root):
    """Timeouts and counts that can flip a verdict, READ from the sources (never duplicated here): module-level constants whose name says so and
    every numeric `timeout=` argument of tools/parity/check_divergence.py and replay_lib.py. A file that cannot be parsed yields a marker."""
    limits = []
    for name in ("check_divergence.py", "replay_lib.py"):
        try:
            with open(os.path.join(root, "tools", "parity", name), encoding="utf-8") as source:
                tree = ast.parse(source.read())
        except (OSError, SyntaxError, ValueError):
            limits.append(f"{name}:UNREADABLE")
            continue
        for node in ast.walk(tree):
            if isinstance(node, ast.Assign) and isinstance(node.value, ast.Constant) and isinstance(node.value.value, (int, float)):
                limits.extend(f"{name}:{target.id}={node.value.value}" for target in node.targets if isinstance(target, ast.Name) and LIMIT_NAME.search(target.id))
            elif isinstance(node, ast.keyword) and node.arg == "timeout" and isinstance(node.value, ast.Constant):
                limits.append(f"{name}:timeout={node.value.value}")
    return sorted(limits)


def oracle_identity(root):
    """Identity of the oracle: content of every tracked file under oracle/ and the pinned upstream/pekko commit (the gitlink recorded in HEAD).
    No network. Without a usable git checkout (archive, bare copy) an explicit NO-GIT marker is used, which differs from any real identity."""
    if not os.path.exists(os.path.join(root, ".git")):
        return "NO-GIT"
    try:
        tracked = subprocess.run(["git", "-C", root, "ls-files", "-z", "--", "oracle"], capture_output=True, check=True).stdout.decode().split("\0")
        pinned = subprocess.run(["git", "-C", root, "ls-tree", "HEAD", "upstream/pekko"], capture_output=True, check=True, text=True).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return "GIT-UNAVAILABLE"
    digest = hashlib.sha256(f"upstream:{pinned};".encode())
    for path in sorted(name for name in tracked if name):
        digest.update(f"{path}:{file_digest(os.path.join(root, path))};".encode())
    return digest.hexdigest()


OWN_ENVIRONMENT_PREFIXES = ("RUST", "CARGO", "RAKKA", "JAVA", "JDK")


def environment_prefixes(root):
    """Our prefixes plus the build-sensitive ones tools/parity/clean_replay_evidence.py lists (read from its source, not copied); a marker if unreadable."""
    try:
        with open(os.path.join(root, "tools", "parity", "clean_replay_evidence.py"), encoding="utf-8") as source:
            for node in ast.walk(ast.parse(source.read())):
                if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "ENVIRONMENT_PREFIXES" for t in node.targets):
                    return OWN_ENVIRONMENT_PREFIXES + tuple(ast.literal_eval(node.value))
    except (OSError, SyntaxError, ValueError):
        pass
    return OWN_ENVIRONMENT_PREFIXES + ("UNREADABLE-PREFIX-LIST",)


def environment_identity(environment, prefixes=OWN_ENVIRONMENT_PREFIXES):
    """Names and hashed values (never plain values) of the variables that can change a build or a test. Cargo sets CARGO_PKG_* itself and two
    RAKKA variables are per-run bookkeeping of the gates, not inputs."""
    ignored = {gates.RUN_ID_ENV, REPLAY_DEADLINE_ENV}
    entries = [f"{name}={hashlib.sha256(value.encode()).hexdigest()}" for name, value in sorted(environment.items())
               if name.startswith(tuple(prefixes)) and not name.startswith("CARGO_PKG_") and name not in ignored]
    return ";".join(entries) + (";prefixes-unreadable" if "UNREADABLE-PREFIX-LIST" in prefixes else "")


def tool_output(command):
    """Standard output of a version command, or a fixed marker when the tool is missing or fails (never a crash)."""
    try:
        completed = subprocess.run(command, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.SubprocessError):
        return "UNAVAILABLE"
    return completed.stdout.strip() if completed.returncode == 0 else "UNAVAILABLE"


def toolchain_identity():
    """Full rustc (host triple, commit hash), cargo and rust-anything versions, plus the content hash of the rust-anything executable PATH resolves."""
    executable = shutil.which("rust-anything")
    executable_digest = file_digest(executable) if executable else "NO-EXECUTABLE"
    return "\n".join([tool_output(["rustc", "-vV"]), tool_output(["cargo", "-V"]), tool_output(["rust-anything", "--version"]),
                      f"rust-anything-sha256={executable_digest}"])


def mutant_key(name, patch, crate_state, harness, config, toolchain):
    payload = json.dumps({"name": name, "patch": list(patch), "crate": crate_state, "harness": harness, "config": config, "toolchain": toolchain}, sort_keys=True)
    return hashlib.sha256(payload.encode()).hexdigest()


class ResultStore:
    def __init__(self, directory):
        self.directory = directory
        os.makedirs(directory, exist_ok=True)

    def _path(self, key):
        return os.path.join(self.directory, key + ".json")

    def get(self, key):
        try:
            with open(self._path(key)) as checkpoint_file:
                return json.load(checkpoint_file)
        except (OSError, ValueError):
            return None

    def put(self, key, record):
        partial_checkpoint_path = self._path(key) + f".{os.getpid()}.tmp"
        with open(partial_checkpoint_path, "w") as checkpoint_file:
            json.dump(record, checkpoint_file)
        os.replace(partial_checkpoint_path, self._path(key))     # atomic: a cancelled run never leaves a half-written checkpoint

    def is_fresh(self, key):
        record = self.get(key)
        return bool(record) and record.get("outcome") == "DETECTED"


# ---------- budget, authorization, planning ----------

def authorization_error(max_mutants, max_minutes, authorized):
    if authorized:
        return None
    if max_mutants is not None and max_mutants > DEFAULT_MAX_MUTANTS:
        return f"refused: --max-mutants {max_mutants} exceeds the default cap of {DEFAULT_MAX_MUTANTS}; a larger run needs --authorize-full-mutants (explicit Owner authorization)"
    if max_minutes is not None and max_minutes > DEFAULT_MAX_MINUTES:
        return f"refused: --max-minutes {max_minutes} exceeds the default cap of {DEFAULT_MAX_MINUTES}; a longer run needs --authorize-full-mutants (explicit Owner authorization)"
    return None


def mutant_timeout(remaining_seconds):
    """One mutant never outlives the time budget (at least 1 s so the child gets to start and be reported as TIMEOUT)."""
    if remaining_seconds is None:
        return PER_MUTANT_TIMEOUT
    return max(1, min(PER_MUTANT_TIMEOUT, int(remaining_seconds)))


def ensure_control(store, control_key, run_control, budget_limited=False):
    """'CLEAN' when the unmutated crate replays clean for this state: from the checkpoint, or by running `run_control()` (exit code) now.
    Called on every run, including a resumed one that executes no mutant: a DETECTED result proves nothing if the control never passed."""
    if store.is_fresh("control-" + control_key):
        return "CLEAN"
    code = run_control()
    if code == BUDGET_EXHAUSTED_EXIT or (code == TIMED_OUT and budget_limited):   # the budget ended before the control could: INCOMPLETE
        return "UNVERIFIED"
    if code == 0:
        store.put("control-" + control_key, {"outcome": "DETECTED"})
        return "CLEAN"
    if code == 1:   # the control replayed and diverged from Pekko: a real regression of the crate
        store.put("control-" + control_key, {"outcome": "FAILED"})
        return "FAILED"
    return "ERROR"   # could not build/run (exit 2), cancelled (143), hung, killed: an invalid run says nothing about the code, and is not stored


def is_budget_limited(remaining_seconds):
    """True when the time budget, not the per-mutant limit, bounds this mutant's timeout."""
    return remaining_seconds is not None and remaining_seconds < GENUINE_TIMEOUT_SECONDS


def control_key(root, harness, toolchain):
    """Key of the unmutated-crate control: the whole crate state (a regression in a file no mutant targets must invalidate it), the harness and rustc."""
    return hashlib.sha256(f"{harness};{toolchain};{crate_fingerprint(root)}".encode()).hexdigest()


def run_guarded(store, control_key_value, run_control, run_mutants, budget_limited=False):
    """Control first: mutants run, and so can be stored as DETECTED, only against a crate whose unmutated replay is clean.
    -> (control verdict, mutant report or None when the control was FAILED or UNVERIFIED)."""
    control = ensure_control(store, control_key_value, run_control, budget_limited)
    if control != "CLEAN":
        return control, None
    return control, run_mutants()


def execute_mutant(name, result_file, launch, elapsed, budget_limited=False):
    """Runs one mutant through `launch()` (its exit code). A result file from an earlier run is deleted first, so a child that
    dies without writing is a HARNESS_ERROR and never inherits an old verdict."""
    if os.path.exists(result_file):
        os.unlink(result_file)
    code = launch()
    seconds = round(elapsed(), 1)
    if code == BUDGET_EXHAUSTED_EXIT:   # it gave up waiting for the replay lock: no replay ran, the mutant stays pending
        return {"outcome": "BUDGET_EXHAUSTED", "seconds": seconds}
    if code == TIMED_OUT:   # killed by the shrinking time budget: not a verdict on the mutant, it stays pending
        return {"outcome": "BUDGET_EXHAUSTED" if budget_limited else "TIMEOUT", "seconds": seconds}
    try:
        with open(result_file) as result_json_file:
            outcome, passed, total, line = json.load(result_json_file)["mutants"][name]
        verdict_path = None
        if outcome in ("DETECTED", "UNDETECTED"):
            verdict_path = "fast-kill" if line.startswith("fast-kill") else "full-replay"
        return {"outcome": outcome, "passed": passed, "total": total, "line": line[:200], "seconds": seconds, "verdict_path": verdict_path}
    except (OSError, ValueError, KeyError):
        return {"outcome": "HARNESS_ERROR", "seconds": seconds, "line": f"no result (exit {code})"}


def run_plan(ordered, keys, store, execute, clock, max_mutants, max_seconds, key_now=None):
    """Runs the not-yet-fresh mutants in order until a budget is spent. Every result is stored before the next mutant starts.
    `key_now(name)` recomputes a mutant's key from the files as they are now: a result is stored only if the key is the same before
    and after the run (edits or a branch switch during a long run would otherwise file a verdict under the key of different code)."""
    start = clock()
    ran, pending, fresh_before, stopped_by, outcomes, paths = 0, [], 0, None, {}, {}
    for name, _tier in ordered:
        fresh = store.is_fresh(keys[name])
        if not fresh:
            if stopped_by is None and max_mutants is not None and ran >= max_mutants:
                stopped_by = "count budget"
            if stopped_by is None and max_seconds is not None and clock() - start >= max_seconds:
                stopped_by = "time budget"
            if stopped_by:       # pending: it claims no evidence, so there is nothing to re-validate
                pending.append(name)
                continue
        if key_now is not None and key_now(name) != keys[name]:   # a cached DETECTED, or a mutant about to run, must belong to the code as it is now
            outcomes[name] = "INPUTS_CHANGED"
            continue
        if fresh:
            fresh_before += 1
            outcomes[name] = "DETECTED"
            continue
        record = execute(name)
        if key_now is not None and key_now(name) != keys[name]:
            outcomes[name] = "INPUTS_CHANGED"
            ran += 1
            continue
        if record["outcome"] == "BUDGET_EXHAUSTED":
            stopped_by = "time budget"
            pending.append(name)
            continue
        store.put(keys[name], {**record, "name": name})
        outcomes[name] = record["outcome"]
        if record.get("verdict_path"):
            paths[record["verdict_path"]] = paths.get(record["verdict_path"], 0) + 1
        ran += 1
    return {"ran": ran, "pending": pending, "fresh_before": fresh_before, "stopped_by": stopped_by, "outcomes": outcomes, "paths": paths}


def exit_code(undetected, errors, pending, control):
    if undetected or control == "FAILED":
        return 1
    if errors or control == "ERROR":
        return 2
    return 3 if pending or control == "UNVERIFIED" else 0


def summary_text(total, detected, undetected, errors, pending, stopped_by, control, paths=None):
    lines = [f"MUTANTS fresh-detected {detected}/{total}  undetected {len(undetected)}  errors {len(errors)}  pending {len(pending)}  control {control}"]
    for label, names in (("UNDETECTED", undetected), ("ERROR", errors), ("PENDING", pending)):
        if names:
            lines.append(f"{label} ({len(names)}): " + ", ".join(names[:4]) + (" ..." if len(names) > 4 else ""))
    if paths:
        lines.append(f"verdict paths (this run): fast-kill {paths.get('fast-kill', 0)}, full replay {paths.get('full-replay', 0)}")
    if stopped_by:
        lines.append(f"stopped by {stopped_by}; rerun the same command to resume (fresh results are kept)")
    return "\n".join(lines)


# ---------- process control ----------

def _leader_has_exited(pid):
    """True once the group leader is dead (a zombie), WITHOUT reaping it: the zombie keeps the pid (and so the group id) reserved, so the
    signals below can only ever reach our own group, never a foreign process that got the same pid. (`os.waitid` does not exist on macOS.)"""
    state = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True).stdout.strip()
    return state == "" or state.startswith("Z")


def _kill_group(process, term_grace=5.0, after_leader_grace=1.0):
    """SIGTERM to the group, then SIGKILL to whatever is still in it (descendants may ignore SIGTERM or outlive the leader)."""
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except (ProcessLookupError, PermissionError):   # macOS answers EPERM for a group holding only our zombie leader: it is empty
        pass
    deadline = time.time() + term_grace
    while not _leader_has_exited(process.pid) and time.time() < deadline:
        time.sleep(0.1)
    time.sleep(after_leader_grace)       # descendants get the same chance to exit cleanly
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass
    process.wait()                       # reap the leader last


def child_environment(run_started, budget_seconds, base=None):
    """The environment of a child process: the absolute deadline of the run's budget, so that its wait for the replay lock consumes that budget."""
    environment = dict(os.environ if base is None else base)
    if budget_seconds is not None:
        environment[REPLAY_DEADLINE_ENV] = str(run_started + budget_seconds)
    return environment


def run_cancellable(command, timeout, log_path, cwd=None, environment=None):
    """Runs `command` in its own process group, output to log_path. Returns its exit code or TIMED_OUT. Any interruption
    (SIGTERM turned into SystemExit, Ctrl-C) kills the whole group before propagating."""
    with open(log_path, "w") as log:
        process = subprocess.Popen(command, cwd=cwd, env=environment, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return process.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            _kill_group(process)
            return TIMED_OUT
        except BaseException:
            _kill_group(process)
            raise


# ---------- driver ----------

def git_changed(base):
    return changed_files(base)      # shared, NUL-separated parser; an unknown base is a UsageError


def option(argv, flag, default=None, cast=int):
    if flag not in argv:
        return default
    position = argv.index(flag) + 1
    if position >= len(argv) or argv[position].startswith("--"):
        raise UsageError(f"{flag} needs a valid value")
    try:
        return cast(argv[position])
    except ValueError:
        raise UsageError(f"{flag} needs a valid value") from None


def settle_control(outcomes, control_key_when_verified, control_key_now):
    """The control verified at the start only vouches for the state it ran on: if the crate or harness moved since, the run cannot pass."""
    if control_key_when_verified == control_key_now:
        return outcomes
    return {**outcomes, "(control)": "INPUTS_CHANGED"}


ACTIVE_RUN_MARKER = ".active"
_ACTIVE_RUN_MARKERS = []


REGISTRY_LOCK_FILE = ".registry.lock"


@contextlib.contextmanager
def registry_lock(base_directory):
    """Registering a run and pruning runs are mutually exclusive: a prune never sees a directory whose `.active` marker is not locked yet."""
    with open(os.path.join(base_directory, REGISTRY_LOCK_FILE), "a") as lock_file:
        fcntl.flock(lock_file, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(lock_file, fcntl.LOCK_UN)


def new_run_directory(base_directory, clock=time.time, pid=os.getpid, after_directory_created=None):
    """A private directory for one run's result files and logs (checkpoints stay shared in the store, keyed by content)."""
    os.makedirs(base_directory, exist_ok=True)
    name = f"{time.strftime('%Y%m%dT%H%M%S', time.gmtime(clock()))}-{pid()}-{os.urandom(4).hex()}"
    path = os.path.join(base_directory, name)
    with registry_lock(base_directory):
        os.makedirs(path)
        if after_directory_created is not None:      # a test seam: the instant between creating the directory and marking it active
            after_directory_created()
        marker = os.open(os.path.join(path, ACTIVE_RUN_MARKER), os.O_RDWR | os.O_CREAT)   # a raw descriptor: flock held until this process exits
        fcntl.flock(marker, fcntl.LOCK_EX | fcntl.LOCK_NB)
        _ACTIVE_RUN_MARKERS.append(marker)
    return path


RUN_DIRECTORY_NAME = re.compile(r"^\d{8}T\d{6}-\d+-[0-9a-f]+$")
RUN_DIRECTORIES_KEPT = 10


def run_is_active(run_directory):
    """True while some process holds the run's marker lock (a crashed run releases it, so it counts as finished)."""
    try:
        with open(os.path.join(run_directory, ACTIVE_RUN_MARKER), "r+") as marker:
            try:
                fcntl.flock(marker, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                return True
            fcntl.flock(marker, fcntl.LOCK_UN)
            return False
    except OSError:
        return False


SCRATCH_OWNER_MARKER = ".owner-pid"
SCRATCH_OWNER_IN_NAME = re.compile(r"^pekko-mutants-(\d+)-")
PARTIAL_CHECKPOINT = re.compile(r"^.+\.(\d+)\.tmp$")
STAGING_BINARY = re.compile(r"^\.staging-(\d+)-[0-9a-f]+\.tmp$")


def process_is_alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True        # it exists, it is just not ours
    return True


def recover_after_crash(store_directory, scratch_root, pid_alive=process_is_alive, binaries_directory=None):
    """Removes what a process killed with SIGKILL left behind (it cannot clean up after itself): partial checkpoints, scratch workspaces and
    half-published binaries whose owner process is dead. Anything owned by a living process, or of unknown owner, is left alone
    (active runs are protected by their marker lock, see prune_run_directories)."""
    report = {"checkpoints_removed": 0, "scratch_removed": 0, "staging_removed": 0}

    def sweep(directory, pattern, counter):
        for name in os.listdir(directory) if os.path.isdir(directory) else []:
            matched = pattern.match(name)
            if matched and not pid_alive(int(matched.group(1))):
                try:
                    os.unlink(os.path.join(directory, name))
                    report[counter] += 1
                except OSError:
                    pass

    sweep(store_directory, PARTIAL_CHECKPOINT, "checkpoints_removed")
    if binaries_directory:
        sweep(binaries_directory, STAGING_BINARY, "staging_removed")
    for name in os.listdir(scratch_root) if os.path.isdir(scratch_root) else []:
        if not name.startswith("pekko-mutants-"):
            continue
        named_owner = SCRATCH_OWNER_IN_NAME.match(name)
        if named_owner:    # the owner is part of the name from the moment the directory exists: no window without an owner
            owner = int(named_owner.group(1))
        else:
            try:
                with open(os.path.join(scratch_root, name, SCRATCH_OWNER_MARKER)) as owner_file:
                    owner = int(owner_file.read().strip())
            except (OSError, ValueError):
                continue   # no owner in the name, no marker, or not a pid: the owner is unknown, so it is not ours to delete
        if not pid_alive(owner):
            shutil.rmtree(os.path.join(scratch_root, name), ignore_errors=True)
            report["scratch_removed"] += 1
    return report


def prune_run_directories(base_directory, keep=RUN_DIRECTORIES_KEPT):
    """Removes all but the newest `keep` FINISHED run directories (names sort by time). An active run keeps its directory however many
    runs start after it; anything not named like a run directory is left alone."""
    if not os.path.isdir(base_directory):
        return []
    with registry_lock(base_directory):
        runs = sorted(name for name in os.listdir(base_directory) if RUN_DIRECTORY_NAME.match(name))
        runs = [name for name in runs if not run_is_active(os.path.join(base_directory, name))]
        removed = runs[:-keep] if keep else runs
        for name in removed:
            shutil.rmtree(os.path.join(base_directory, name), ignore_errors=True)
    return removed


def mutant_result_file(run_directory, mutant_name):
    return os.path.join(run_directory, mutant_name + ".json")


def main(argv):
    sys.path.insert(0, os.path.join(ROOT, "tools", "parity"))
    import check_divergence as cd
    authorized = "--authorize-full-mutants" in argv
    max_mutants = option(argv, "--max-mutants", None if authorized else DEFAULT_MAX_MUTANTS)
    max_minutes = option(argv, "--max-minutes", None if authorized else DEFAULT_MAX_MINUTES)
    refusal = authorization_error(max_mutants, max_minutes, authorized)
    if refusal:
        print(refusal)
        return 2
    fast_kill = "--no-fast-kill" not in argv
    all_mutants = {**cd.MUTANTS, **cd.TOOL_MUTANTS}
    files = {name: (("tools/parity/" if name in cd.TOOL_MUTANTS else CRATE) + mutant[0]) for name, mutant in all_mutants.items()}
    edges = import_edges(ROOT)
    stale = find_stale_patterns(cd.MUTANTS, ROOT) + find_stale_patterns(cd.TOOL_MUTANTS, ROOT, "tools/parity/")
    ordered = order_mutants([name for name in all_mutants if name not in stale], files, git_changed(option(argv, "--base", DEFAULT_BASE, str)), edges)
    toolchain = toolchain_identity()
    harness = harness_fingerprint(ROOT)
    crate_state = crate_fingerprint(ROOT)
    keys = {name: mutant_key(name, all_mutants[name][:3], crate_state, harness, {"fast_kill": fast_kill}, toolchain) for name in all_mutants}
    store = ResultStore(STORE_DIR)
    if "--list" in argv:
        for name, tier in ordered:
            print(f"{tier:9} {'fresh' if store.is_fresh(keys[name]) else 'stale':5} {name}")
        return 0
    recovered = recover_after_crash(STORE_DIR, tempfile.gettempdir(), binaries_directory=os.path.join(ROOT, ".gates", "binaries"))
    if any(recovered.values()):
        print(f"recovered after a killed run: {recovered['checkpoints_removed']} partial checkpoint(s), {recovered['scratch_removed']} scratch "
              f"workspace(s), {recovered['staging_removed']} half-published binary(ies)")
    run_directory = new_run_directory(os.path.join(STORE_DIR, "runs"))
    prune_run_directories(os.path.join(STORE_DIR, "runs"))
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))

    budget_seconds = None if max_minutes is None else max_minutes * 60
    run_started = time.time()

    def execute(name):
        result_file = mutant_result_file(run_directory, name)
        started = time.time()
        command = [PY, os.path.join(ROOT, "tools/parity/check_divergence.py"), name, "--skip-control", f"--result-json={result_file}"] + ([] if fast_kill else ["--no-fast-kill"])
        remaining = None if budget_seconds is None else budget_seconds - (started - run_started)
        launch = lambda: run_cancellable(command, mutant_timeout(remaining), os.path.join(run_directory, name + ".log"), cwd=ROOT,
                                         environment=child_environment(run_started, budget_seconds))
        return execute_mutant(name, result_file, launch, lambda: time.time() - started, budget_limited=is_budget_limited(remaining))

    ckey = control_key(ROOT, harness, toolchain)
    run_control = lambda: run_cancellable([PY, os.path.join(ROOT, "tools/parity/check_divergence.py"), "--control-only"], mutant_timeout(budget_seconds), os.path.join(run_directory, "control.log"), cwd=ROOT,
                                      environment=child_environment(run_started, budget_seconds))

    def key_now(name):
        return mutant_key(name, all_mutants[name][:3], crate_fingerprint(ROOT), harness_fingerprint(ROOT), {"fast_kill": fast_kill}, toolchain)

    def run_mutants():
        left = None if budget_seconds is None else budget_seconds - (time.time() - run_started)   # the control's time counts against the budget
        return run_plan(ordered, keys, store, execute, time.time, max_mutants, left, key_now=key_now)

    control, report = run_guarded(store, ckey, run_control, run_mutants, budget_limited=is_budget_limited(budget_seconds))
    if report is None:   # nothing ran: report what is already proved and what is pending
        report = run_plan(ordered, keys, store, execute, time.time, 0, None, key_now=key_now)
        report["stopped_by"] = f"control {control}"
    outcomes = {**report["outcomes"], **{name: "STALE_PATTERN" for name in stale}}
    outcomes = settle_control(outcomes, ckey, control_key(ROOT, harness_fingerprint(ROOT), toolchain))
    undetected = [name for name, outcome in outcomes.items() if outcome == "UNDETECTED"]
    errors = [name for name, outcome in outcomes.items() if outcome not in ("DETECTED", "UNDETECTED")]
    detected = sum(1 for o in outcomes.values() if o == "DETECTED")
    text = summary_text(len(all_mutants), detected, undetected, errors, report["pending"], report["stopped_by"], control, report.get("paths"))
    print(text)
    if stale:
        print(f"STALE patterns, not executed ({len(stale)}): " + ", ".join(stale[:6]) + (" ..." if len(stale) > 6 else ""))
    return exit_code(undetected, errors, report["pending"], control)


VERDICTS = {0: "PASS", 1: "FAIL", 2: "ERROR", 3: "INCOMPLETE", 143: "CANCELLED"}   # Q-X-20, accepted by the Owner (2026-11-21)


def verdict(code):
    return VERDICTS.get(code, "ERROR")


def run_as_script(argv):
    """Runs main(), prints the one-line verdict and exits with its code (143 after a cancellation, checkpoints already on disk)."""
    try:
        code = main(argv)
    except UsageError as problem:
        print(f"refused: {problem}")
        code = 2
    except SystemExit as stop:
        code = stop.code if isinstance(stop.code, int) else 2
    except KeyboardInterrupt:      # Ctrl-C: the process group was already killed by run_cancellable and the checkpoints are on disk
        code = 143
    except Exception:              # the run itself was invalid (disk full, missing git/rustc...): ERROR, never the FAIL of a surviving mutant
        traceback.print_exc()
        code = 2
    if "--list" not in argv:     # a listing runs nothing: it must never print a verdict that could be read as a pass
        print(f"VERDICT {verdict(code)} (exit {code})")
    sys.exit(code)


if __name__ == "__main__":
    run_as_script(sys.argv[1:])
