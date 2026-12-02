"""Shared helpers of gate_pr.py and post_merge.py (standard library only; no LLM)."""
import json, os, subprocess, time

BRANCH = "feat/pekko-rust-pilot-migration"
PEKKO_PATH = "upstream/pekko"
REFERENCES = (os.environ.get("RAKKA_PEKKO_REFERENCE"), "/private/tmp/rakka-postmerge/upstream/pekko")   # a local checkout speeds the submodule clone up; optional


def run(cmd, cwd=None, **kw):
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, **kw)


def git(wt, *args):
    return run(["git", "-C", wt, *args])


def save(path, data):
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f, indent=2, sort_keys=True)
    os.replace(tmp, path)


def load(path):
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except (ProcessLookupError, PermissionError, TypeError, OverflowError):
        return False


def init_pekko(wt, sha):
    """Initializes the Pekko submodule at the gitlink of `sha` and verifies it is exactly that and clean. -> (ok, why)."""
    link = git(wt, "ls-tree", sha, PEKKO_PATH).stdout.split()
    expected = link[2] if len(link) >= 3 else None
    if not expected:
        return False, f"{sha} has no {PEKKO_PATH} gitlink"
    refs = [r for r in REFERENCES if r and os.path.exists(os.path.join(r, ".git"))]
    attempts = [["--reference", r] for r in refs] + [[]]
    for extra in attempts:
        git(wt, "submodule", "update", "--init", "--recursive", *extra)
        status = git(wt, "submodule", "status", "--recursive").stdout.splitlines()
        if status and all(l.startswith(" ") for l in status) and any(l.startswith(" " + expected) for l in status):
            return True, expected
    return False, f"the Pekko submodule is not exactly {expected} and clean: {status}"


def detach(cmd, log_path):
    """Starts `cmd` in its own session under caffeinate; it survives the terminal and Claude Code. -> pid"""
    log = open(log_path, "w")
    return subprocess.Popen(["caffeinate", "-ims", *cmd], stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT, start_new_session=True).pid


def stamp():
    return time.strftime("%Y%m%d-%H%M%S")
