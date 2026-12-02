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
from certify_logic import (alive, durations, engine_summary, family_of, final_verdict, is_infrastructure, load, pace, parse_options, resume_compatible,
                           run, save, sha256_files, tail, tally)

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
    save(os.path.join(evidence, "state.json"), state)
    save(os.path.join(evidence, "registry.json"), info["registry"])
    log = open(os.path.join(evidence, "supervisor.log"), "w")
    proc = subprocess.Popen(["caffeinate", "-ims", "python3.12", "-I", SELF, "_run", evidence], stdin=subprocess.DEVNULL,
                            stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    print(f"started in the background (caffeinate pid {proc.pid}); it keeps running if this terminal or Claude Code closes\nevidence: {evidence}\nstatus:   python3.12 {SELF} status")
    return 0


