#!/usr/bin/env python3.12
"""External PR gate for a published change. Standard library only; no LLM; never merges.

  gate_pr.py start --worktree DIR --sha SHA [--branch B]   verify, `cargo clean` the worktree, then run `tools/gates/gates.py pr --no-reuse` in the background (caffeinate)
  gate_pr.py status                                        stage, duration, last log lines
  gate_pr.py result                                        gate-report.md (APPROVED or BLOCKED by the gate; merge still needs the Owner)

DIR must be a linked worktree named rakka-cert-<sha12>: its target/ is deleted.
Verifies before running: HEAD is exactly SHA, the tree is clean, the SHA is what the remote branch B points to (published), the Pekko submodule is the gitlink's.
Every log is kept in gate-runs/<sha12>/<stamp>/ (nothing is deleted). Evidence is valid only for that SHA.
"""
import os, shutil, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _common as c

BASE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(BASE, "gate-runs")
SELF = os.path.abspath(__file__)
PR_TARGET_SECONDS, PR_OPERATIVE_SECONDS, PR_ABSOLUTE_SECONDS = 300, 600, 900  # Owner 2026-12-09: optimization target / operative budget / absolute maximum


def options(args):
    out, it = {}, iter(args)
    for a in it:
        if a in ("--worktree", "--sha", "--branch"):
            out[a[2:]] = next(it, None)
    return out


def latest():
    runs = sorted(os.path.join(ROOT, a, b) for a in (os.listdir(ROOT) if os.path.isdir(ROOT) else []) if os.path.isdir(os.path.join(ROOT, a))
                  for b in os.listdir(os.path.join(ROOT, a)) if os.path.isfile(os.path.join(ROOT, a, b, "state.json")))
    return max(runs, key=os.path.basename) if runs else None


def not_disposable(wt, sha):
    """Why `cargo clean` must not run in `wt`; None for a throwaway certification worktree."""
    name = f"rakka-cert-{sha[:12]}"
    dirs = c.git(wt, "rev-parse", "--absolute-git-dir", "--path-format=absolute", "--git-common-dir", "--show-toplevel").stdout.split("\n")
    if os.path.basename(wt) != name or len(dirs) < 3 or dirs[0] == dirs[1] or dirs[2] != wt:
        return f"{wt} is not a dedicated certification worktree: `git worktree add --detach <dir>/{name} {sha}` (the gate deletes its target/)"
    if os.path.islink(os.path.join(wt, "target")):
        return f"{wt}/target is a symlink: `cargo clean` would delete outside the worktree"


def start(args):
    requested_at = time.time()
    o = options(args)
    wt, sha, branch = o.get("worktree"), o.get("sha"), o.get("branch") or c.BRANCH
    problems = []
    if not wt or not sha or not os.path.isdir(wt):
        print("usage: gate_pr.py start --worktree DIR --sha SHA [--branch B]")
        return 2
    wt = os.path.realpath(wt)
    refusal = not_disposable(wt, sha)
    if refusal:
        print(f"FAIL {refusal}\nNOT STARTED")
        return 1
    head = c.git(wt, "rev-parse", "HEAD").stdout.strip()
    if head != sha:
        problems.append(f"HEAD is {head}, expected {sha}")
    dirty = c.git(wt, "status", "--porcelain=v1", "--untracked-files=all").stdout.strip()
    if dirty:
        problems.append("the tree is not clean: " + dirty.replace("\n", "; ")[:300])
    pushed_branch = c.git(wt, "branch", "--show-current").stdout.strip() or branch
    remote = c.git(wt, "ls-remote", "origin", f"refs/heads/{pushed_branch}").stdout.split()
    if not remote or remote[0] != sha:
        problems.append(f"origin/{pushed_branch} is {remote[0] if remote else 'absent'}, not the reviewed SHA: push first (the gate certifies exactly what is published)")
    ok, why = c.init_pekko(wt, sha)
    if not ok:
        problems.append(why)
    for tool in ("python3.12", "cargo", "rustc", "rust-anything", "caffeinate", "java"):
        if shutil.which(tool) is None:
            problems.append(f"missing tool: {tool}")
    if problems:
        print("\n".join("FAIL " + p for p in problems) + "\nNOT STARTED")
        return 1
    evidence = os.path.join(ROOT, sha[:12], c.stamp())
    os.makedirs(evidence)
    c.save(os.path.join(evidence, "state.json"), {"status": "LAUNCHING", "sha": sha, "worktree": wt, "branch": pushed_branch, "evidence": evidence,
                                                "requested_at": requested_at})
    pid = c.detach(["python3.12", "-I", SELF, "_run", evidence], os.path.join(evidence, "supervisor.log"))
    print(f"started in the background (pid {pid}); evidence: {evidence}\nstatus: python3.12 {SELF} status")
    return 0


def run_gate(evidence):
    state = c.load(os.path.join(evidence, "state.json"))
    wt, sha = state["worktree"], state["sha"]
    refusal = not_disposable(wt, sha)          # checked again: `_run` is reachable without `start`
    if refusal:
        state.update(status="FINISHED", exit_code=1, verdict="BLOCKED", duration_seconds=0, notes=[refusal])
        c.save(os.path.join(evidence, "state.json"), state)
        print(f"FAIL {refusal}")
        return 1
    state.update(status="RUNNING", supervisor_pid=os.getpid(), started=time.strftime("%Y-%m-%dT%H:%M:%S"))
    c.save(os.path.join(evidence, "state.json"), state)
    t0 = time.time()
    # an ambient or configured target-dir or build-dir would be cleaned instead
    inside = os.path.join(wt, "target")
    env = {**os.environ, "CARGO_TARGET_DIR": inside, "CARGO_BUILD_BUILD_DIR": inside}
    env.pop("CARGO_LLVM_COV_TARGET_DIR", None)
    with open(os.path.join(evidence, "gate.log"), "w") as log:
        # always cold: with a warm target/ a second run of the same SHA would take less than a certification does
        subprocess.run(["cargo", "clean"], cwd=wt, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, check=True)
        log.flush()
        # --no-reuse: reused evidence would report a shorter certification and reopen the budget that scripts/mutate takes from it
        code = subprocess.run(["python3.12", "tools/gates/gates.py", "pr", "--no-reuse"], cwd=wt, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT).returncode
    seconds = round(time.time() - state.get("requested_at", t0))
    if os.path.isdir(os.path.join(wt, ".gates", "logs")):
        shutil.copytree(os.path.join(wt, ".gates", "logs"), os.path.join(evidence, "gate-logs"), dirs_exist_ok=True)
    head_after = c.git(wt, "rev-parse", "HEAD").stdout.strip()
    changed = c.git(wt, "status", "--porcelain=v1").stdout.strip()
    versions = {t: c.run([t, "--version"]).stdout.strip() for t in ("rustc", "cargo", "python3.12")}
    verdict = "APPROVED" if code == 0 and head_after == sha else "BLOCKED"
    notes = []
    if head_after != sha:
        notes.append(f"HEAD moved during the gate: {head_after}")
    if seconds > PR_ABSOLUTE_SECONDS:
        verdict = "BLOCKED"
        notes.append(f"duration {seconds} s exceeds the {PR_ABSOLUTE_SECONDS} s absolute maximum of the PR gate: BLOCKED, a defect to fix, validation not weakened")
    elif seconds > PR_OPERATIVE_SECONDS:
        verdict = "BLOCKED"
        notes.append(f"duration {seconds} s exceeds the {PR_OPERATIVE_SECONDS} s operative budget of the PR gate: BLOCKED unless the Owner's explicit exception is recorded, validation not weakened")
    elif seconds > PR_TARGET_SECONDS:
        notes.append(f"duration {seconds} s exceeds the {PR_TARGET_SECONDS} s optimization target of the PR gate (within the operative budget): reported, validation not weakened")
    state.update(status="FINISHED", exit_code=code, verdict=verdict, duration_seconds=seconds, finished=time.strftime("%Y-%m-%dT%H:%M:%S"), toolchain=versions,
                 tree_changes_after=changed, notes=notes)
    c.save(os.path.join(evidence, "state.json"), state)
    tail = "".join(open(os.path.join(evidence, "gate.log"), errors="replace").readlines()[-25:])
    open(os.path.join(evidence, "gate-report.md"), "w").write(
        f"# PR gate: {verdict}\n\n- SHA: `{sha}` (clean tree verified before; published on origin/{state['branch']})\n- Command: `python3.12 tools/gates/gates.py pr --no-reuse`, exit {code}, {seconds} s\n"
        f"- Toolchain: {versions}\n- Tree changes after (engine outputs expected): {changed or 'none'}\n- Notes: {'; '.join(notes) or 'none'}\n"
        f"- Logs: `{evidence}/gate.log`, `{evidence}/gate-logs/`\n\nThis never merges. The merge needs the Owner's express authorization; evidence is valid only for this SHA.\n\n```\n{tail}```\n")
    return 0


def status(_a):
    ev = latest()
    s = c.load(os.path.join(ev, "state.json")) if ev else None
    if not s:
        print("no gate run")
        return 1
    live = c.alive(s.get("supervisor_pid"))
    print(f"run {ev}\nstatus {s['status']}{' (alive)' if live else ''}  sha {s['sha'][:12]}")
    if s["status"] == "RUNNING" and not live:
        print("WARNING: supervisor gone without a final state; rerun `start`")
    if s.get("verdict"):
        print(f"{s['verdict']} exit {s['exit_code']} in {s['duration_seconds']} s  ({ev}/gate-report.md)")
    else:
        try:
            print("".join(open(os.path.join(ev, "gate.log"), errors="replace").readlines()[-5:]))
        except OSError:
            pass
    return 0


def result(_a):
    ev = latest()
    path = os.path.join(ev, "gate-report.md") if ev else None
    if not path or not os.path.exists(path):
        print("no report yet")
        return 1
    print(open(path).read())
    return 0


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    table = {"start": start, "status": status, "result": result, "_run": lambda a: run_gate(a[0])}
    if cmd not in table:
        print(__doc__)
        sys.exit(2)
    os.makedirs(ROOT, exist_ok=True)
    sys.exit(table[cmd](sys.argv[2:]))
