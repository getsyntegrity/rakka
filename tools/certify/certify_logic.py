"""Pure logic of the Rakka exhaustive mutant certification supervisor (Q-X-23): constants, small helpers and the decision functions the supervisor and its tests share. Standard library only."""
import hashlib, json, os, re, subprocess

INFRA_BUILD_ERROR = re.compile(r"couldn't read `[^`]*`: No such file or directory|failed to (?:read|load) (?:manifest|lock)|Cargo\.lock.*(?:missing|needs to be updated)|no matching package")
# Fixed messages the engine (tools/parity/check_divergence.py) emits as HARNESS_ERROR only when the UNMUTATED control or the scratch workspace is at fault, never the mutant.
INFRA_HARNESS_ERROR = re.compile(r"^(?:the authoritative Cargo\.lock is missing|the cases directory is missing|the unit tests fail on the unmutated tree"
                                 r"|the control does not pass every test alone|no test of the control binary could be listed to run alone)")
OUTCOMES = ("DETECTED", "UNDETECTED", "BUILD_ERROR", "PATCH_ERROR", "HARNESS_ERROR", "TIMEOUT", "INDETERMINATE")
ENGINE_VERDICTS = {0: "PASS", 1: "FAIL", 2: "ERROR", 3: "INCOMPLETE", 143: "CANCELLED", -15: "CANCELLED"}


# ---------- small helpers ----------

def run(cmd, cwd=None, **kw):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, **kw)


def load(path):
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def save(path, data):
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f, indent=2, sort_keys=True)
    os.replace(tmp, path)


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except (ProcessLookupError, PermissionError, TypeError, OverflowError):
        return False


def tail(path, n):
    try:
        return "".join(open(path, errors="replace").readlines()[-n:])
    except OSError:
        return "(missing)\n"


def sha256_files(root, paths):
    digest = hashlib.sha256()
    for path in sorted(paths):
        digest.update(path.encode() + b"\0")
        with open(os.path.join(root, path), "rb") as f:
            digest.update(hashlib.sha256(f.read()).digest())
    return digest.hexdigest()


def sha256_file(path):
    """Hex sha256 of the bytes of a file, or None when it cannot be read."""
    try:
        with open(path, "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()
    except OSError:
        return None


def parse_options(args):
    options, rest = {}, []
    it = iter(args)
    for a in it:
        if a in ("--worktree", "--sha", "--run"):
            options[a[2:]] = next(it, None)
        else:
            rest.append(a)
    return options, rest


# ---------- pure logic (unit tested in test_certify.py) ----------

def is_infrastructure(outcome, line):
    """True only for PROVEN infrastructure failure: the result text itself carries mechanical evidence that the harness, not the mutant, failed. Nothing is inferred.
    A BUILD_ERROR or HARNESS_ERROR whose text matches INFRA_BUILD_ERROR: cargo itself could not read a file, manifest or lock, or the lock does not fit (no mutant source involved).
    A HARNESS_ERROR whose text starts with one of INFRA_HARNESS_ERROR: fixed engine messages about a missing authoritative Cargo.lock or cases directory in the scratch workspace,
    or about the unmutated control failing (a control failure cannot be caused by a mutant). Everything else (any other HARNESS_ERROR, an ordinary BUILD_ERROR, PATCH_ERROR,
    TIMEOUT, INDETERMINATE, a test binary that aborts) is a result of that mutant: it is recorded and the campaign continues, but it can never be certified."""
    text = line or ""
    if outcome == "HARNESS_ERROR":
        return bool(INFRA_HARNESS_ERROR.match(text) or INFRA_BUILD_ERROR.search(text))
    return outcome == "BUILD_ERROR" and bool(INFRA_BUILD_ERROR.search(text))


def family_of(path):
    if path.startswith("tools/"):
        return "tools"
    parts = path.replace("crates/rakka-actor/src/", "").split("/")
    return parts[0] if len(parts) > 1 else "src-root"


def tally(results):
    counts = {k: 0 for k in OUTCOMES}
    other = 0
    for row in results:
        if row["outcome"] in counts:
            counts[row["outcome"]] += 1
        else:
            other += 1
    counts["OTHER"] = other
    return counts


def engine_summary(text):
    """Parses the engine's one-line summary: fresh-detected D/T undetected U errors E pending P control C."""
    m = re.search(r"MUTANTS fresh-detected (\d+)/(\d+)\s+undetected (\d+)\s+errors (\d+)\s+pending (\d+)\s+control (\S+)", text)
    return None if not m else {"detected": int(m[1]), "total": int(m[2]), "undetected": int(m[3]), "errors": int(m[4]), "pending": int(m[5]), "control": m[6]}


def registry_problems(recorded_sha256, current_sha256, registered, engine_ids):
    """Why registry.json cannot be trusted at report time: unreadable now, no hash recorded at start, changed since start, the engine's mutant list unreadable, or its ids differ."""
    if current_sha256 is None:
        return ["registry.json is unreadable at report time"]
    problems = []
    if recorded_sha256 is None:
        problems.append("state.json records no registry sha256 at start")
    elif recorded_sha256 != current_sha256:
        problems.append("registry.json changed since the start of the run (sha256 differs from the one in state.json)")
    if engine_ids is None:
        problems.append("the engine's mutant list cannot be read")
    elif set(registered) != set(engine_ids):
        problems.append(f"registry ids differ from the engine's mutant list: only in the registry: {sorted(set(registered) - set(engine_ids))}, only in the engine: {sorted(set(engine_ids) - set(registered))}")
    return problems


def final_verdict(end_reason, engine_code, summary, rows, registered, smoke_ok, chain_problems=(), unreadable_rows=0, registry_issues=()):
    """CERTIFIED only when every registered mutant has a row, every row is DETECTED, the engine exited 0, its summary agrees (control CLEAN, all detected, zero undetected,
    errors and pending) and the smoke passed (smoke_ok must be True: False or None, no smoke result, is never enough).
    The catalog `registered` is the mutant registry the preflight records as registry.json; the rows must be exactly that set: none missing, none extra, none duplicated, and the chain of resumed runs they come from is intact (`chain_problems` empty; every link has the sha, engine identity and worktree of the run and lies inside the evidence root) and no results line was unreadable (`unreadable_rows` is 0). The rows, not the summary text, decide: any unresolved or missing row, or rows and summary that disagree, is never CERTIFIED."""
    if end_reason in ("PREFLIGHT_FAILED", "ENGINE_VALIDATION_FAILED", "SMOKE_FAILED", "ABORTED_INFRASTRUCTURE", "CANCELLED_BEFORE_CAMPAIGN"):
        return end_reason
    verdict = ENGINE_VERDICTS.get(engine_code, "ERROR")
    if verdict != "PASS":
        return verdict
    total = len(registered)
    outcome_of = {row["name"]: row["outcome"] for row in rows}
    rows_agree = bool(registered) and len(rows) == len(outcome_of) and set(outcome_of) == set(registered) and all(outcome == "DETECTED" for outcome in outcome_of.values())
    summary_agrees = bool(summary) and summary["control"] == "CLEAN" and summary["detected"] == total == summary["total"] \
        and summary["undetected"] == summary["errors"] == summary["pending"] == 0
    return "CERTIFIED" if smoke_ok is True and rows_agree and summary_agrees and not chain_problems and not unreadable_rows and not registry_issues else "INCONSISTENT"


def verdict_exit_code(verdict):
    return 0 if verdict == "CERTIFIED" else 1


def pace(times, window=10):
    """Seconds per mutant over the last `window` completions, or None."""
    recent = sorted(times)[-window:]
    if len(recent) < 3:
        return None
    return (recent[-1] - recent[0]) / (len(recent) - 1)


def resume_compatible(previous, sha, engine_id, worktree):
    return bool(previous) and previous.get("sha") == sha and previous.get("engine_id") == engine_id and previous.get("worktree") == worktree


def durations(rows):
    """Per mutant seconds from completion gaps (the engine is sequential); the first gap includes the control. -> {family: [count, seconds]}"""
    out, previous = {}, None
    for row in sorted(rows, key=lambda r: r["time"]):
        seconds = row["time"] - previous if previous is not None else row.get("since_start", 0)
        previous = row["time"]
        entry = out.setdefault(row["family"], [0, 0.0])
        entry[0] += 1
        entry[1] += seconds
    return {k: {"mutants": v[0], "seconds": round(v[1]), "seconds_per_mutant": round(v[1] / v[0]) if v[0] else 0} for k, v in out.items()}

