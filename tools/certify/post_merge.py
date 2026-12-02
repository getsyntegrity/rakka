#!/usr/bin/env python3.12
"""After the correction is merged: verify the integrated SHA, create a NEW certification worktree, initialize the exact Pekko submodule and launch
`certify.py start` (stages A-E, in the background, no human and no LLM). Standard library only.

  post_merge.py --sha INTEGRATED_SHA [--repo DIR] [--branch B]

Checks: the SHA is on origin/<branch> (fetched read-only), the correction (`stage_corpus` in tools/parity/check_divergence.py) is in it, the new worktree
path does not exist. Nothing existing is touched: the old worktree (/private/tmp/rakka-postmerge), its checkpoints and every runs/ directory stay as they are.
Status afterwards: python3.12 certify.py status
"""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _common as c

BASE = os.path.dirname(os.path.abspath(__file__))
LOG_ROOT = os.path.join(os.environ.get("RAKKA_CERTIFICATION_HOME") or BASE, "post-merge")   # same pattern as certify.py; unset, the original location
HOME = os.path.expanduser("~")


def main(argv):
    o = {argv[i]: argv[i + 1] for i in range(0, len(argv) - 1, 2) if argv[i].startswith("--")}
    sha = o.get("--sha")
    repo = os.path.expanduser(o.get("--repo", "~/workspace/pablogore/rakka"))
    branch = o.get("--branch", c.BRANCH)
    if not sha or len(sha) != 40:
        print("usage: post_merge.py --sha <40-char integrated SHA> [--repo DIR] [--branch B]")
        return 2
    problems = []
    if c.git(repo, "rev-parse", "--git-dir").returncode != 0:
        print(f"not a git repository: {repo}")
        return 2
    fetch = c.git(repo, "fetch", "origin", branch)
    if fetch.returncode != 0:
        problems.append("fetch of origin/" + branch + " failed: " + fetch.stderr.strip()[-200:])
    elif c.git(repo, "merge-base", "--is-ancestor", sha, f"origin/{branch}").returncode != 0 or c.git(repo, "cat-file", "-t", sha).stdout.strip() != "commit":
        problems.append(f"{sha} is not on origin/{branch}: it is not integrated")
    elif "def stage_corpus" not in c.git(repo, "show", f"{sha}:tools/parity/check_divergence.py").stdout:
        problems.append(f"{sha} does not contain the scratch-layout correction (stage_corpus)")
    worktree = os.path.join(HOME, "workspace/pablogore", f"rakka-cert-{sha[:12]}")
    if os.path.exists(worktree):
        problems.append(f"{worktree} already exists: it is preserved, not reused (remove it yourself or use `certify.py resume` on it)")
    if problems:
        print("\n".join("FAIL " + p for p in problems) + "\nNOT LAUNCHED")
        return 1
    add = c.git(repo, "worktree", "add", "--detach", worktree, sha)
    if add.returncode != 0:
        print("worktree add failed: " + add.stderr.strip()[-300:])
        return 1
    ok, why = c.init_pekko(worktree, sha)
    if not ok:
        print(f"FAIL {why}\nthe worktree {worktree} is kept for inspection; NOT LAUNCHED")
        return 1
    log = LOG_ROOT
    os.makedirs(log, exist_ok=True)
    out = c.run(["python3.12", "-B", os.path.join(BASE, "certify.py"), "start", "--worktree", worktree, "--sha", sha])
    open(os.path.join(log, f"{sha[:12]}-{c.stamp()}.log"), "w").write(out.stdout + out.stderr)
    print(out.stdout + out.stderr)
    print(f"new certification worktree: {worktree}\nstatus: python3.12 {os.path.join(BASE, 'certify.py')} status")
    return out.returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
