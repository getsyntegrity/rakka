#!/usr/bin/env python3.12
"""Rakka exhaustive mutant certification (Q-X-23), autonomous and unattended. Standard library only. No LLM is used, before, during or after.

  certify.py check  --worktree DIR --sha SHA    read-only preflight (stage A), changes nothing
  certify.py start  --worktree DIR --sha SHA    stages A-E in the background under caffeinate; survives the terminal and Claude Code
  certify.py resume --worktree DIR --sha SHA    same, reusing engine checkpoints only if sha, engine identity and worktree are the same
  certify.py status [--run DIR]                 stage, supervisor, progress, verdicts, pace, ETA, resources, evidence path
  certify.py logs [N]                           last N lines of supervisor, engine and stage logs
  certify.py result                             the final report (report.md; report.json beside it)
  certify.py stop                               safe stop (SIGTERM): checkpoints and evidence are kept, verdict CANCELLED

Stages (each failure stops the campaign; nothing is retried, nothing is corrected, no policy or threshold is changed):
  A preflight        exact SHA, Pekko submodule (the gitlink of the SHA), worktree integrity, tools, disk, concurrent runs, engine identity, checkpoint compatibility
  B engine           focused infrastructure/isolation tests, a clean scratch build with the SAME prepare_scratch_workspace the mutants use, the semantic control (rust-anything replay)
  C smoke            a representative sample with evidence-backed expected results, through check_divergence.py, the unit the engine uses per mutant
  D campaign         tools/gates/mutant_runner.py --authorize-full-mutants (all registered mutants, fast-kill, checkpoints, its own control), sequential
  E report           report.md + report.json: verdict, counts, per-family durations, reused evidence, logs, Q-X-23 status (never closed here)

PARALLELISM: 1 worker. The engine has no worker option, serializes replays with a lock and shares target/ and the checkpoint store.
Evidence: runs/<sha12>/<stamp>/ per run; nothing is ever deleted. A new SHA or engine identity gets its own directory and store (its own worktree).
The campaign is authorized by the Owner running `start`/`resume` (Q-X-23); the stages are not re-authorized in between.
"""

import fcntl, json, os, shutil, signal, subprocess, sys, threading, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))   # the supervisor is started with `python3.12 -I`, which drops the script directory from sys.path
from certify_logic import (alive, durations, engine_summary, family_of, final_verdict, is_infrastructure, load, pace, parse_options, registry_problems, resume_compatible,
                           run, save, sha256_file, sha256_files, tail, tally, verdict_exit_code)

# Run evidence lives under BASE/runs. RAKKA_CERTIFICATION_HOME moves it out of the repository; unset, BASE is the directory of this file (the original behaviour).
BASE = os.environ.get("RAKKA_CERTIFICATION_HOME") or os.path.dirname(os.path.abspath(__file__))
EVIDENCE_ROOT = os.path.join(BASE, "runs")
SELF = os.path.abspath(__file__)
MIN_FREE_GIB = 30                      # assumption (builds, binary copies), not a measurement
SAMPLE_SECONDS = 60
POLL_SECONDS = 2
STAGE_TIMEOUT = 1800                   # the engine's own PER_MUTANT_TIMEOUT, unchanged; applies to each stage-B/C process
# Only these paths may differ from the commit before a run: outputs the engine itself rewrites or publishes (replay report, per-mutant divergence reports).
ENGINE_OUTPUTS = ("rust/app-cases/replay-report.md", "rust/divergence-reports/")
TOOLS = ["python3.12", "git", "cargo", "rustc", "rust-anything", "caffeinate", "java", "ps", "pgrep"]
CONCURRENT = r"mutant_runner\.py|check_divergence\.py|tools/gates/gates\.py|classic-parity|rust-anything.*replay"
ENGINE_FOCUSED_TESTS = {
    "tools/parity": ["test_hermetic_builds", "test_scratch_layout", "test_hermetic_builds_integration", "test_binary_isolation", "test_binary_leases",
                     "test_replay_isolation", "test_tool_mutant_isolation", "test_fast_kill", "test_control_phase"],
    "tools/gates": ["test_mutant_runner", "test_input_fingerprint"],
}
# Smoke sample: results expected from recorded evidence (rust/divergence-reports/replay-report-<name>.md show the divergence; the unit and tool mutants are DETECTED by design).
SMOKE = [("mailbox-queue-is-lifo", "DETECTED"), ("utf8-lossy-decoder", "DETECTED"), ("system-queue-drains-newest-first", "DETECTED"),
         ("window-is-not-capped", "DETECTED"), ("na-q-cfg-30-ignores-the-double", "DETECTED")]


# ---------- stage A: preflight ----------

def git(wt, *args):
    return run(["git", "-C", wt, *args])


def registry(wt):
    code = ("import sys,json;sys.path.insert(0,'tools/parity');import check_divergence as c;"
            "print(json.dumps({'files':{**{k:'crates/rakka-actor/'+v[0] for k,v in c.MUTANTS.items()},**{k:'tools/parity/'+v[0] for k,v in c.TOOL_MUTANTS.items()}},"
            "'unit':sorted(c.UNIT_MUTANTS)}))")
    out = run(["python3.12", "-B", "-I", "-c", code], cwd=wt)
    try:
        return json.loads(out.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return None


def engine_identity(wt):
    files = []
    for sub in ("tools/gates", "tools/parity"):
        files += [f"{sub}/{n}" for n in os.listdir(os.path.join(wt, sub)) if n.endswith(".py") and not n.startswith("test_")]
    files.append("Cargo.lock")
    return sha256_files(wt, files)


def preflight(wt, sha, problems, notes, info):
    if not wt or not sha:
        problems.append("--worktree and --sha are required")
        return
    if not os.path.isdir(wt):
        problems.append(f"worktree missing: {wt}")
        return
    wt = os.path.realpath(wt)
    head = git(wt, "rev-parse", "HEAD").stdout.strip()
    if head != sha:
        problems.append(f"HEAD is {head}, expected {sha}")
    info.update(worktree=wt, sha=sha)
    notes.append(f"HEAD {head[:12]} ({git(wt, 'branch', '--show-current').stdout.strip() or 'detached'})")
    gitlink = git(wt, "ls-tree", sha, "upstream/pekko").stdout.split()
    pekko = gitlink[2] if len(gitlink) >= 3 else None
    sub = git(wt, "submodule", "status", "--recursive").stdout.splitlines()
    if not pekko or not any(l.startswith(" " + pekko) for l in sub) or any(l[:1] in "+-U" for l in sub):
        problems.append(f"Pekko submodule is not the gitlink {pekko} of the SHA, or not clean: {sub}")
    info["pekko"] = pekko
    status = [l for l in git(wt, "status", "--porcelain=v1", "--untracked-files=all").stdout.splitlines() if l.strip()]
    unexpected = [l for l in status if not any(l[3:].startswith(p) for p in ENGINE_OUTPUTS)]
    if unexpected:
        problems.append("unexpected modifications in the worktree (nothing is restored or deleted): " + "; ".join(unexpected[:10]))
    info["engine_outputs_dirty"] = [l for l in status if l not in unexpected]
    for tool in TOOLS:
        if shutil.which(tool) is None:
            problems.append(f"missing tool: {tool}")
    for path in ("tools/gates/mutant_runner.py", "tools/parity/check_divergence.py", "Cargo.lock", "cases", "crates/rakka-actor/Cargo.toml"):
        if not os.path.exists(os.path.join(wt, path)):
            problems.append(f"missing {path}")
    if problems:
        return
    reg = registry(wt)
    if not reg or not reg["files"]:
        problems.append("cannot read the mutant registry (check_divergence.py import failed)")
        return
    info.update(registry=reg["files"], total=len(reg["files"]))
    notes.append(f"registered mutants: {len(reg['files'])}")
    missing = [n for n, _ in SMOKE if n not in reg["files"]]
    if missing:
        problems.append(f"smoke mutants not registered: {missing}")
    info["engine_id"] = engine_identity(wt)
    info["rustc"] = run(["rustc", "-V"]).stdout.strip()
    notes.append(f"engine identity {info['engine_id'][:16]} ({info['rustc']})")
    free = shutil.disk_usage(wt).free / 2**30
    notes.append(f"free disk {free:.0f} GiB (minimum {MIN_FREE_GIB})")
    if free < MIN_FREE_GIB:
        problems.append(f"free disk {free:.0f} GiB < {MIN_FREE_GIB} GiB")
    for line in run(["pgrep", "-fl", CONCURRENT]).stdout.splitlines():
        if "certify.py" not in line and line.split()[0] != str(os.getpid()):
            problems.append("concurrent certification/replay process: " + line[:160])
    store = os.path.join(wt, ".gates", "mutants")
    info["checkpoints"] = len([n for n in os.listdir(store) if n != "runs"]) if os.path.isdir(store) else 0
    notes.append(f"engine checkpoints present: {info['checkpoints']}")


def runs_of(sha=None):
    """Run directories, newest last: runs/<sha12>/<stamp>[...] and the legacy runs/<stamp>."""
    found = []
    if os.path.isdir(EVIDENCE_ROOT):
        for a in os.listdir(EVIDENCE_ROOT):
            p = os.path.join(EVIDENCE_ROOT, a)
            if os.path.isfile(os.path.join(p, "state.json")):
                found.append(p)
            elif os.path.isdir(p):
                found += [os.path.join(p, b) for b in os.listdir(p) if os.path.isfile(os.path.join(p, b, "state.json"))]
    found.sort(key=lambda p: os.path.basename(p))
    if sha:
        found = [p for p in found if (load(os.path.join(p, "state.json")) or {}).get("sha") == sha]
    return found


def latest_run(sha=None):
    runs = runs_of(sha)
    return runs[-1] if runs else None


# ---------- commands ----------

def cmd_check(args):
    opts, _ = parse_options(args)
    problems, notes, info = [], [], {}
    preflight(opts.get("worktree"), opts.get("sha"), problems, notes, info)
    print("\n".join("ok   " + n for n in notes) + ("\n" if notes else "") + "\n".join("FAIL " + p for p in problems))
    print("PREFLIGHT " + ("FAILED" if problems else "OK"))
    return 1 if problems else 0


def record_run_inputs(evidence, state, registry):
    """Writes registry.json first, then state.json with the sha256 of that exact file: at report time the file must still hash to it (F1-HARDENING item 5)."""
    save(os.path.join(evidence, "registry.json"), registry)
    save(os.path.join(evidence, "state.json"), {**state, "registry_sha256": sha256_file(os.path.join(evidence, "registry.json"))})


def cmd_start(args, resuming=False):
    opts, _ = parse_options(args)
    problems, notes, info = [], [], {}
    preflight(opts.get("worktree"), opts.get("sha"), problems, notes, info)
    previous = None
    if not problems:
        previous_dir = latest_run(info["sha"])
        previous = load(os.path.join(previous_dir, "state.json")) if previous_dir else None
        if previous and alive(previous.get("supervisor_pid")):
            problems.append("a run is still active: " + previous_dir)
        if resuming:
            if not info["checkpoints"]:
                problems.append("nothing to resume: no engine checkpoints")
            elif not resume_compatible(previous, info["sha"], info["engine_id"], info["worktree"]):
                problems.append("the checkpoints do not belong to this sha, engine identity and worktree: not reused (use a fresh worktree for a new baseline or engine)")
        elif info["checkpoints"]:
            problems.append("the engine already holds checkpoints: a first exhaustive run starts empty. Use `resume` if they are compatible")
    if problems:
        print("\n".join("ok   " + n for n in notes) + "\n" + "\n".join("FAIL " + p for p in problems) + "\nNOT STARTED")
        return 1
    evidence = os.path.join(EVIDENCE_ROOT, info["sha"][:12], time.strftime("%Y%m%d-%H%M%S") + ("-resume" if resuming else ""))
    os.makedirs(os.path.join(evidence, "preserved"))
    wt = info["worktree"]
    report = os.path.join(wt, "rust/app-cases/replay-report.md")
    if info["engine_outputs_dirty"]:
        with open(os.path.join(evidence, "preserved", "git-status-before.txt"), "w") as f:
            f.write("\n".join(info["engine_outputs_dirty"]) + "\n")
    if git(wt, "status", "--porcelain", "--", "rust/app-cases/replay-report.md").stdout.strip():
        shutil.copy2(report, os.path.join(evidence, "preserved", "replay-report.md.before-run"))
        if git(wt, "checkout", "--", "rust/app-cases/replay-report.md").returncode != 0:
            print("could not restore the replay report; NOT STARTED")
            return 1
    prior_ok = resuming and previous and previous.get("stages", {})
    state = {"status": "LAUNCHING", "stage": "A", "stages": {"A": "passed", **({k: v for k, v in prior_ok.items() if k in "BC"} if prior_ok else {})},
             "sha": info["sha"], "pekko": info["pekko"], "worktree": wt, "engine_id": info["engine_id"], "rustc": info["rustc"], "total": info["total"],
             "resume": resuming, "resumed_from": previous.get("evidence") if resuming else None, "evidence": evidence,
             "prior_runs": [os.path.relpath(p, BASE) for p in runs_of()], "notes": notes}
    record_run_inputs(evidence, state, info["registry"])
    log = open(os.path.join(evidence, "supervisor.log"), "w")
    proc = subprocess.Popen(["caffeinate", "-ims", "python3.12", "-I", SELF, "_run", evidence], stdin=subprocess.DEVNULL,
                            stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    print(f"started in the background (caffeinate pid {proc.pid}); it keeps running if this terminal or Claude Code closes\nevidence: {evidence}\nstatus:   python3.12 {SELF} status")
    return 0


IDENTITY_KEYS = ("sha", "engine_id", "worktree")


def same_identity(key, value, expected):
    """A worktree is the same directory when its real path is (a symlinked path is not another worktree); sha and engine identity compare as they are, a missing value never matches."""
    if key == "worktree" and isinstance(value, str) and isinstance(expected, str):
        return os.path.realpath(value) == os.path.realpath(expected)
    return value is not None and value == expected


def inside(root, path):
    root, path = os.path.realpath(root), os.path.realpath(path)
    return path.startswith(root + os.sep)


def read_result_rows(path, skipped):
    """The rows of one results.jsonl. A line that is not valid UTF-8, is blank, is not JSON, or is not an object with a text name and a text outcome is appended to `skipped` and never raises."""
    rows = []
    try:
        with open(path, "rb") as f:
            for line in f:
                try:
                    row = json.loads(line.decode("utf-8"))
                except ValueError:                  # not UTF-8, not JSON, or a blank line (a line cut by a kill is one of these)
                    skipped.append(line.decode("utf-8", "replace"))
                    continue
                if isinstance(row, dict) and isinstance(row.get("name"), str) and isinstance(row.get("outcome"), str):
                    rows.append(row)
                else:
                    skipped.append(line.decode("utf-8", "replace"))
    except OSError:
        pass
    return rows


def carried_rows(evidence, seen=None, problems=None, skipped=None, expected=None, root=None):
    """The per-mutant rows (results.jsonl, appended after each mutant) of a run and of the chain of runs it resumed, oldest first; a later row of the same mutant wins.
    A broken chain is described in `problems`: the rows found are still returned, but the report can never certify. Broken means a cycle, a run whose state.json is missing or
    unreadable, a link outside `root` (EVIDENCE_ROOT by default), or a link whose sha, engine_id or worktree differs from `expected` (the identity of the resuming run).
    A results line that cannot be read (cut by a kill) is tolerated so a resume can re-run that mutant, but it is appended to `skipped`: the final report counts it and cannot certify."""
    seen = seen if seen is not None else set()
    problems = problems if problems is not None else []
    skipped = skipped if skipped is not None else []
    root = root or EVIDENCE_ROOT
    if not evidence:
        return []
    if not inside(root, evidence):
        problems.append(f"resumed chain leaves the evidence root: {evidence}")
        return []
    if evidence in seen:
        problems.append(f"resumed chain has a cycle at {evidence}")
        return []
    seen.add(evidence)
    state = load(os.path.join(evidence, "state.json"))
    if state is None:
        problems.append(f"resumed chain broken: state.json missing or unreadable in {evidence}")
    for key in IDENTITY_KEYS:
        if state is not None and expected and not same_identity(key, state.get(key), expected.get(key)):
            problems.append(f"resumed chain link {evidence} has another {key}: {state.get(key)!r}, expected {expected.get(key)!r}")
    rows = carried_rows((state or {}).get("resumed_from"), seen, problems, skipped, expected, root)
    return rows + read_result_rows(os.path.join(evidence, "results.jsonl"), skipped)      # an unreadable line is tolerated here (the resume re-runs it), counted, and the final report is never CERTIFIED


class Supervisor:
    def __init__(self, evidence):
        self.evidence = evidence
        self.state_path = os.path.join(evidence, "state.json")
        self.state = load(self.state_path)
        self.wt = self.state["worktree"]
        self.registry = load(os.path.join(evidence, "registry.json")) or {}        # an unreadable file is reported by registry_problems at report time
        self.current = None
        self.cancelled = False
        self.rows = []              # one per finished mutant in the campaign: name, outcome, line, family, time
        self.chain_problems = []
        self.skipped_lines = []
        self.carried = carried_rows(self.state.get("resumed_from"), {evidence}, self.chain_problems, self.skipped_lines, {k: self.state.get(k) for k in IDENTITY_KEYS})   # rows recorded by the interrupted runs this one resumes; a re-run of the same mutant supersedes them
        self.start_epoch = time.time()

    def engine_mutant_ids(self):
        """The mutant ids of the engine itself, read now from the worktree; None when they cannot be read."""
        current = registry(self.wt)
        return set(current["files"]) if current and current.get("files") else None

    def set(self, **kw):
        self.state.update(kw)
        save(self.state_path, self.state)

    def stage(self, letter):
        self.state["stage"] = letter
        save(self.state_path, self.state)

    def on_term(self, *_):
        self.cancelled = True
        if self.current and self.current.poll() is None:
            try:
                os.killpg(self.current.pid, signal.SIGTERM)    # the engine turns SIGTERM into CANCELLED and keeps its checkpoints
            except ProcessLookupError:
                pass

    def call(self, cmd, cwd, log, timeout=STAGE_TIMEOUT):
        """Runs a stage process in its own group; -> exit code (143 cancelled, -999 timeout)."""
        with open(log, "w") as out:
            self.current = subprocess.Popen(cmd, cwd=cwd, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return self.current.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            os.killpg(self.current.pid, signal.SIGKILL)
            self.current.wait()
            return -999
        finally:
            if self.cancelled:
                return 143

    def stage_b(self):
        self.stage("B")
        if self.state["stages"].get("B") == "passed":
            return True            # resumed under the same sha, engine identity and worktree
        for sub, modules in ENGINE_FOCUSED_TESTS.items():
            code = self.call(["python3.12", "-B", "-m", "unittest", *modules], os.path.join(self.wt, sub), os.path.join(self.evidence, f"stage-b-tests-{sub.split('/')[1]}.log"), timeout=1800)
            if code != 0:
                self.set(failure=f"focused tests of {sub} exit {code}")
                return False
        # a clean scratch build through the very function the mutants use is test_hermetic_builds_integration (above); the semantic control follows
        code = self.call(["python3.12", "tools/parity/check_divergence.py", "--control-only"], self.wt, os.path.join(self.evidence, "stage-b-control.log"))
        if code != 0:
            self.set(failure=f"semantic control (rust-anything replay of the unmutated crate) exit {code}")
            return False
        self.state["stages"]["B"] = "passed"
        save(self.state_path, self.state)
        return True

    def stage_c(self):
        self.stage("C")
        if self.state["stages"].get("C") == "passed":
            return True
        os.makedirs(os.path.join(self.evidence, "smoke"), exist_ok=True)
        results = {}
        for name, expected in SMOKE:
            result = os.path.join(self.evidence, "smoke", name + ".json")
            code = self.call(["python3.12", "tools/parity/check_divergence.py", name, "--skip-control", f"--result-json={result}"], self.wt,
                             os.path.join(self.evidence, "smoke", name + ".log"))
            data = load(result)
            outcome = (data or {}).get("mutants", {}).get(name, [None])[0] if data else None
            results[name] = {"expected": expected, "outcome": outcome, "exit": code}
            if outcome != expected:
                self.set(smoke=results, failure=f"smoke mutant {name}: expected {expected}, got {outcome} (exit {code})")
                return False
        self.state["stages"]["C"] = "passed"
        self.set(smoke=results)
        return True

    def read_new_results(self, run_dir, seen):
        for n in sorted(os.listdir(run_dir)) if os.path.isdir(run_dir) else []:
            if not n.endswith(".json") or n in seen:
                continue
            path = os.path.join(run_dir, n)
            data = load(path)
            if not data or "mutants" not in data:
                continue                       # still being written: read it on the next poll
            seen.add(n)
            for name, row in data["mutants"].items():
                self.rows.append({"name": name, "outcome": row[0], "line": (row[3] or "")[:300], "family": family_of(self.registry.get(name, "")),
                                  "time": os.path.getmtime(path), "since_start": os.path.getmtime(path) - self.start_epoch})
                with open(os.path.join(self.evidence, "results.jsonl"), "a") as f:
                    f.write(json.dumps(self.rows[-1]) + "\n")
                if is_infrastructure(row[0], row[3]):
                    return name, row
        return None

    def stage_d(self):
        self.stage("D")
        runs_dir = os.path.join(self.wt, ".gates", "mutants", "runs")
        before = set(os.listdir(runs_dir)) if os.path.isdir(runs_dir) else set()
        engine_log = os.path.join(self.evidence, "engine.log")
        cmd = ["python3.12", "tools/gates/mutant_runner.py", "--authorize-full-mutants", "--base", self.state["sha"]]
        self.set(engine_command=cmd, campaign_started=time.strftime("%Y-%m-%dT%H:%M:%S"), campaign_epoch=time.time())
        self.start_epoch = time.time()
        with open(engine_log, "w") as out:
            self.current = subprocess.Popen(cmd, cwd=self.wt, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
        self.set(engine_pid=self.current.pid)
        stop, run_dir, seen, infra = threading.Event(), [None], set(), None
        threading.Thread(target=self.sampler, args=(stop, run_dir), daemon=True).start()
        while self.current.poll() is None:
            if run_dir[0] is None and os.path.isdir(runs_dir):
                new = sorted(set(os.listdir(runs_dir)) - before)
                if new:
                    run_dir[0] = os.path.join(runs_dir, new[-1])
                    self.set(engine_run_dir=run_dir[0])
            if run_dir[0] and infra is None:
                infra = self.read_new_results(run_dir[0], seen)
                if infra:
                    self.set(abort_reason=f"infrastructure failure proven by {infra[0]}: {infra[1][0]}: {(infra[1][3] or '')[:300]}")
                    self.on_term()
            time.sleep(POLL_SECONDS)
        stop.set()
        if run_dir[0] is None and os.path.isdir(runs_dir) and set(os.listdir(runs_dir)) - before:
            run_dir[0] = os.path.join(runs_dir, sorted(set(os.listdir(runs_dir)) - before)[-1])    # an engine that finished between two polls
        if run_dir[0]:
            if infra is None:
                infra = self.read_new_results(run_dir[0], seen)          # the same path as the polling read: an infrastructure row seen only now still aborts
                if infra:
                    self.set(abort_reason=f"infrastructure failure proven by {infra[0]}: {infra[1][0]}: {(infra[1][3] or '')[:300]}")
            shutil.copytree(run_dir[0], os.path.join(self.evidence, "engine-run"), dirs_exist_ok=True)
        return self.current.returncode, bool(infra)

    def sampler(self, stop, run_dir):
        out = os.path.join(self.evidence, "progress.tsv")
        with open(out, "a") as f:
            f.write("time\tresults\tload1\tfree_gib\n")
        while not stop.wait(SAMPLE_SECONDS):
            if run_dir[0] and os.path.isdir(run_dir[0]):
                shutil.copytree(run_dir[0], os.path.join(self.evidence, "engine-run"), dirs_exist_ok=True)
            with open(out, "a") as f:
                f.write(f"{time.strftime('%Y-%m-%dT%H:%M:%S')}\t{len(self.rows)}\t{os.getloadavg()[0]:.1f}\t{shutil.disk_usage(self.wt).free / 2**30:.0f}\n")

    def report(self, end_reason, engine_code, aborted):
        summary = engine_summary(open(os.path.join(self.evidence, "engine.log"), errors="replace").read()) if os.path.exists(os.path.join(self.evidence, "engine.log")) else None
        counts, total = tally(self.rows), self.state["total"]
        reused = max(0, summary["detected"] - counts["DETECTED"]) if summary else 0
        not_run = max(0, total - len(self.rows) - reused)
        ran_now = {row["name"] for row in self.rows}
        carried = [row for row in {row["name"]: row for row in self.carried}.values() if row["name"] not in ran_now]   # latest result of each mutant of the resumed runs, unless re-run now
        merged = carried + self.rows                     # duplicates inside this run stay visible: the verdict rejects them
        smoke_ok = self.state.get("stages", {}).get("C") == "passed"
        registry_issues = registry_problems(self.state.get("registry_sha256"), sha256_file(os.path.join(self.evidence, "registry.json")), set(self.registry), self.engine_mutant_ids())
        verdict = final_verdict(end_reason, engine_code, summary, merged, set(self.registry), smoke_ok, self.chain_problems, len(self.skipped_lines), registry_issues)
        reason = f"unreadable result rows: {len(self.skipped_lines)}" if self.skipped_lines and verdict == "INCONSISTENT" else None
        if self.cancelled and verdict == "CERTIFIED":
            verdict = "CANCELLED"                          # the supervisor was told to stop: a verdict reached while stopping is never CERTIFIED
        wall = round(time.time() - self.start_epoch) if self.state.get("campaign_epoch") else 0
        data = {"verdict": verdict, "sha": self.state["sha"], "pekko": self.state["pekko"], "engine_id": self.state["engine_id"], "rustc": self.state["rustc"],
                "worktree": self.wt, "total_mutants": total, "counts_this_run": counts, "reused_fresh_detected": reused, "not_run": not_run,
                "smoke_ok": smoke_ok, "engine_exit": engine_code, "engine_summary": summary, "smoke": self.state.get("smoke"), "failure": self.state.get("failure") or self.state.get("abort_reason"),
                "duration_seconds_campaign": wall, "durations_by_family": durations(self.rows), "resumed_from": self.state.get("resumed_from"), "chain_problems": self.chain_problems, "inconsistent_reason": reason, "registry_problems": registry_issues,
                "reused_provenance": ("checkpoints of an earlier run with the same sha, engine identity and worktree: " + str(self.state.get("resumed_from"))) if reused else "none",
                "logs": {"supervisor": "supervisor.log", "engine": "engine.log", "per_mutant": "engine-run/<mutant>.log", "stages": "stage-b-*.log, smoke/*.log"},
                "errors": [r for r in merged if r["outcome"] != "DETECTED"][:50],
                "q_x_23": "OPEN. This report never closes it; closing needs the Owner."}
        save(os.path.join(self.evidence, "report.json"), data)
        with open(os.path.join(self.evidence, "report.md"), "w") as f:
            f.write(f"# Certification report: {verdict}\n\n- SHA: `{data['sha']}` (Pekko `{data['pekko']}`)\n- Engine identity: `{data['engine_id']}` ({data['rustc']})\n"
                    f"- Registered mutants: {total}\n- Smoke passed: {smoke_ok}\n- Q-X-23: {data['q_x_23']}\n- Duration of the campaign: {wall} s\n- Failure/abort: {data['failure'] or 'none'}\n- Inconsistent reason: {reason or 'none'}\n\n"
                    "| outcome | count (this run) |\n|---|---|\n" + "".join(f"| {k} | {v} |\n" for k, v in counts.items()) +
                    f"| REUSED fresh DETECTED | {reused} |\n| NOT RUN | {not_run} |\n\nReused evidence: {data['reused_provenance']}\n\n"
                    "## Duration by family\n\n| family | mutants | seconds | s/mutant |\n|---|---|---|---|\n" +
                    "".join(f"| {k} | {v['mutants']} | {v['seconds']} | {v['seconds_per_mutant']} |\n" for k, v in sorted(data["durations_by_family"].items())) +
                    "\n## Non-DETECTED results\n\n" + ("".join(f"- {r['name']}: {r['outcome']} {r['line'][:160]!r}\n" for r in data["errors"]) or "none\n") +
                    f"\nLogs: see `{self.evidence}`.\n")
        return verdict

    def main(self):
        lock = open(os.path.join(EVIDENCE_ROOT, ".lock"), "w")
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            print("another certification supervisor holds the lock; abort")
            return 2
        signal.signal(signal.SIGTERM, self.on_term)
        signal.signal(signal.SIGINT, self.on_term)
        self.set(status="RUNNING", started=time.strftime("%Y-%m-%dT%H:%M:%S"), started_epoch=time.time(), supervisor_pid=os.getpid())
        end_reason, code, aborted = None, None, False
        if not self.stage_b():
            end_reason = "CANCELLED_BEFORE_CAMPAIGN" if self.cancelled else "ENGINE_VALIDATION_FAILED"
        elif not self.stage_c():
            end_reason = "CANCELLED_BEFORE_CAMPAIGN" if self.cancelled else "SMOKE_FAILED"
        else:
            code, aborted = self.stage_d()
            end_reason = "ABORTED_INFRASTRUCTURE" if aborted else "CAMPAIGN"
        self.stage("E")
        final = self.report(end_reason, code, aborted)
        for src, dst in (("rust/app-cases/replay-report.md", "replay-report.md.after-run"),):
            if os.path.exists(os.path.join(self.wt, src)):
                shutil.copy2(os.path.join(self.wt, src), os.path.join(self.evidence, "preserved", dst))
        with open(os.path.join(self.evidence, "git-status-after.txt"), "w") as f:
            f.write(git(self.wt, "status", "--porcelain=v1").stdout + "HEAD " + git(self.wt, "rev-parse", "HEAD").stdout)
        self.set(status="FINISHED", verdict=final, exit_code=code, finished=time.strftime("%Y-%m-%dT%H:%M:%S"))
        print(f"{final}; engine exit {code}")      # Q-X-23 is never closed here
        return verdict_exit_code(final)


def cmd_run(args):
    return Supervisor(args[0]).main()


def cmd_status(args):
    opts, _ = parse_options(args)
    evidence = opts.get("run") or latest_run()
    state = load(os.path.join(evidence, "state.json")) if evidence else None
    if not state:
        print("no run found")
        return 1
    live = alive(state.get("supervisor_pid"))
    print(f"run      {evidence}\nstatus   {state['status']}{' (supervisor alive)' if live else ''}   stage {state.get('stage', '?')}   sha {str(state.get('sha'))[:12]}")
    if state["status"] in ("RUNNING", "LAUNCHING") and not live:
        print("WARNING  supervisor is gone without a final state (killed/rebooted): `resume` recovers safely from the checkpoints")
    if state.get("failure") or state.get("abort_reason"):
        print("failure  " + str(state.get("failure") or state.get("abort_reason")))
    rows = read_result_rows(os.path.join(evidence, "results.jsonl"), [])
    total = state.get("total") or 0
    counts = tally(rows)
    print(f"mutants  processed {len(rows)}/{total}  pending {max(0, total - len(rows))}   " + "  ".join(f"{k} {v}" for k, v in counts.items() if v))
    if state.get("campaign_epoch") and state["status"] == "RUNNING":
        print(f"elapsed  {round((time.time() - state['campaign_epoch']) / 60)} min in the campaign ({round((time.time() - state['started_epoch']) / 60)} min total)")
    per = pace([r["time"] for r in rows if isinstance(r.get("time"), (int, float))])
    if per:
        print(f"pace     {per:.0f} s/mutant over the last 10; ETA {max(0, total - len(rows)) * per / 3600:.1f} h (an estimate: the mix of fast-kill and full replay varies)")
    elif rows:
        print("pace     not enough samples for an estimate")
    if rows:
        print(f"last     {rows[-1]['name']} {rows[-1]['outcome']} at {time.strftime('%H:%M:%S', time.localtime(rows[-1]['time'])) if isinstance(rows[-1].get('time'), (int, float)) else '?'}")
    try:
        wt = state["worktree"]
        print(f"resource load {os.getloadavg()[0]:.1f}  free disk {shutil.disk_usage(wt).free / 2**30:.0f} GiB")
    except OSError:
        pass
    if state.get("verdict"):
        print(f"FINAL    {state['verdict']}  (python3.12 {SELF} result)")
    return 0


def cmd_logs(args):
    n = int(args[0]) if args else 40
    evidence = latest_run()
    if not evidence:
        print("no run found")
        return 1
    for name in ("supervisor.log", "engine.log"):
        print(f"--- {name} (last {n})\n" + tail(os.path.join(evidence, name), n))
    print(f"stage and per-mutant logs: {evidence}/stage-b-*.log, smoke/, engine-run/")
    return 0


def cmd_result(_args):
    evidence = latest_run()
    report = os.path.join(evidence, "report.md") if evidence else None
    if not report or not os.path.exists(report):
        print("no report yet (use status)")
        return 1
    print(open(report).read())
    return 0


def cmd_stop(_args):
    evidence = latest_run()
    state = load(os.path.join(evidence, "state.json")) if evidence else None
    if not state or not alive(state.get("supervisor_pid")):
        print("no active run")
        return 1
    os.kill(state["supervisor_pid"], signal.SIGTERM)
    print("SIGTERM sent: the current process is stopped, checkpoints and evidence are kept, the verdict becomes CANCELLED. Follow with `status`.")
    return 0


def main(argv):
    commands = {"check": cmd_check, "start": cmd_start, "resume": lambda a: cmd_start(a, True), "status": cmd_status, "logs": cmd_logs,
                "result": cmd_result, "stop": cmd_stop, "_run": cmd_run}
    if not argv or argv[0] not in commands:
        print(__doc__)
        return 2
    os.makedirs(EVIDENCE_ROOT, exist_ok=True)
    return commands[argv[0]](argv[1:])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
