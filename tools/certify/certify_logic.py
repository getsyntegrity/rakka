"""Pure logic of the Rakka exhaustive mutant certification supervisor (Q-X-23): constants, small helpers and the decision functions the supervisor and its tests share. Standard library only."""
import hashlib, json, os, re, subprocess

INFRA_BUILD_ERROR = re.compile(r"couldn't read `[^`]*`: No such file or directory|failed to (?:read|load) (?:manifest|lock)|Cargo\.lock.*(?:missing|needs to be updated)|no matching package")
OUTCOMES = ("DETECTED", "UNDETECTED", "BUILD_ERROR", "PATCH_ERROR", "HARNESS_ERROR", "TIMEOUT")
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
    """True only for what the supervisor can PROVE is the harness and not the mutant; anything else stays a recorded per-mutant result."""
    if outcome == "HARNESS_ERROR":
        return True
    return outcome == "BUILD_ERROR" and bool(INFRA_BUILD_ERROR.search(line or ""))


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


def final_verdict(end_reason, engine_code, summary, counts, total, smoke_ok=True):
    """PASS only with every registered mutant fresh DETECTED, a CLEAN control and nothing else; anything doubtful is never a PASS."""
    if end_reason in ("PREFLIGHT_FAILED", "ENGINE_VALIDATION_FAILED", "SMOKE_FAILED", "ABORTED_INFRASTRUCTURE", "CANCELLED_BEFORE_CAMPAIGN"):
        return end_reason
    verdict = ENGINE_VERDICTS.get(engine_code, "ERROR")
    if verdict != "PASS":
        return verdict
    if not (smoke_ok and summary and summary["control"] == "CLEAN" and summary["detected"] == total == summary["total"]
            and summary["undetected"] == summary["errors"] == summary["pending"] == 0 and counts["DETECTED"] <= total):
        return "INCONSISTENT"
    return "PASS"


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

