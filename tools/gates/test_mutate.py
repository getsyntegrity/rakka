"""Behavioral tests for scripts/mutate: throwaway repository and a stub cargo (adapted from SimLab .github/scripts/test_mutate.py)."""
import json, os, pathlib, shutil, subprocess, tempfile, time, unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[2] / "scripts" / "mutate"
BASE_REF = "refs/remotes/origin/feat/pekko-rust-pilot-migration"
# The stub runs the tree's own build.sh / clippy.sh, and `test` emulates libtest --exact over files t/<name>.
STUB = """#!/bin/sh
[ "$1" = build ] && exec sh ./build.sh
[ "$1" = clippy ] && exec sh ./clippy.sh
while [ "$1" != --exact ]; do shift; done; shift; ok=0 bad=0
for n; do case $(cat "t/$n") in ok) echo "test $n ... ok"; ok=$((ok + 1)) ;; gone) ;;
  noisy) printf "test $n ... "; echo "thread panicked" >&2; echo FAILED; bad=$((bad + 1)) ;;
  *) echo "test $n ... FAILED"; bad=$((bad + 1)) ;; esac; done
echo "test result: x. $ok passed; $bad failed; 0 ignored; 0 measured; 0 filtered out"; [ $bad = 0 ]
"""
TREE = {"build.sh": 'sh ./probe.sh; grep -qx ok build || { echo "error[E0308]: x"; exit 101; }\n', "probe.sh": ":\n", "build": "ok\n",
        "clippy.sh": 'grep -qx ok lint || { echo "  = note: \\`-D unused-variables\\`"; exit 101; }\n', "lint": "ok\n",
        "t/a": "ok\n", "t/other": "ok\n"}


def patch(name, old, new):
    return "--- a/%s\n+++ b/%s\n@@ -1 +1 @@\n-%s\n+%s\n" % (name, name, old, new)


class MutateTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.mkdtemp(dir=pathlib.Path.home() / ".cache")
        self.addCleanup(shutil.rmtree, tmp, True)
        self.tmp = pathlib.Path(tmp).resolve()
        self.repo, home = self.tmp / "repo", self.tmp / "home"
        (home / ".cargo/bin").mkdir(parents=True)
        (home / ".cargo/bin/cargo").write_text(STUB)
        (home / ".cargo/bin/cargo").chmod(0o755)
        self.env = dict(os.environ, HOME=str(home), XDG_STATE_HOME=str(self.tmp / "state"), GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t",
                        GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t", GIT_CONFIG_NOSYSTEM="1")
        self.git("init", "-q", str(self.repo), cwd=self.tmp)
        self.base = self.commit(dict(TREE, **{"scripts/mutate": SCRIPT.read_text()}))
        self.git("update-ref", BASE_REF, self.base)
        self.cand = self.commit({"note": "y\n"})

    def git(self, *args, cwd=None):
        return subprocess.run(["git", *args], cwd=cwd or self.repo, env=self.env, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, files):
        for name, text in files.items():
            (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
            (self.repo / name).write_text(text)
        self.git("add", "-A")
        self.git("commit", "-qm", "c")
        return self.git("rev-parse", "HEAD")

    def mutate(self, *args, **env):
        return subprocess.run(["sh", str(SCRIPT), *map(str, args)], cwd=self.repo, env=dict(self.env, **env), capture_output=True, text=True)

    def validation(self, **over):
        run = self.tmp / "gate"
        run.mkdir(exist_ok=True)
        (run / "state.json").write_text(json.dumps(dict({"sha": self.cand, "verdict": "APPROVED", "duration_seconds": 1}, **over), indent=2))
        return run

    def plan(self, *mutants, text=None):
        plan = pathlib.Path(tempfile.mkdtemp(dir=self.tmp))
        lines = []
        for name, diff, test in mutants:
            (plan / name).write_text(diff)
            lines.append("mutant %s %s p/lib/%s\n" % (name, name, test))
        (plan / "plan").write_text(text if text is not None else "".join(lines))
        return plan

    def campaign(self, *mutants, **env):
        started = self.mutate("--validated", self.validation(), self.cand, self.plan(*mutants), **env)
        self.assertEqual(started.returncode, 0, started.stderr)
        run = pathlib.Path(started.stdout.split("run_dir=")[1].split()[0])
        deadline = time.monotonic() + 60  # monotonic does not run while the machine sleeps
        while (status := self.mutate("--status", run).stdout).startswith("RUNNING") and time.monotonic() < deadline:
            time.sleep(0.1)
        record = (run / "record").read_text()
        found = dict(line.split()[0:1] and (line.split()[0][7:], line.split("result=")[1].split()[0]) for line in record.splitlines() if line.startswith("mutant="))
        return status.split()[0], found, record, run

    def test_classifies_each_mutant_and_a_survivor_fails_the_campaign(self):
        status, found, record, run = self.campaign(
            ("killed", patch("t/a", "ok", "bad"), "a"), ("survived", patch("t/other", "ok", "bad"), "a"),
            ("invalid", patch("t/a", "nothing", "bad"), "a"), ("type", patch("build", "ok", "no"), "a"),
            ("lint", patch("lint", "ok", "no"), "a"), ("missing", patch("t/a", "ok", "gone"), "a"))
        self.assertEqual(found, {"killed": "KILLED", "survived": "SURVIVED", "invalid": "INVALID", "type": "COMPILE_ERROR",
                                 "lint": "STATICALLY_REJECTED", "missing": "ERROR"})
        self.assertEqual(status, "FAIL")
        self.assertIn("candidate=" + self.cand, record)
        self.assertEqual(list(run.glob("w-*")), [])
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_only_detections_pass_and_a_timeout_is_not_one(self):
        self.assertEqual(self.campaign(("k", patch("t/a", "ok", "bad"), "a"))[0], "PASS")
        status, found, _, _ = self.campaign(("slow", patch("probe.sh", ":", "sleep 30"), "a"), RAKKA_MUTATE_EXPERIMENT_SECONDS="3")
        self.assertEqual((status, found), ("INCOMPLETE", {"slow": "TIMEOUT"}))

    def test_a_broken_baseline_is_incomplete(self):
        self.cand = self.commit({"t/a": "bad\n"})
        status, found, record, _ = self.campaign(("k", patch("t/other", "ok", "bad"), "a"))
        self.assertEqual((status, found), ("INCOMPLETE", {}))
        self.assertIn("baseline result=FAIL", record)

    def test_candidate_code_cannot_write_outside_its_work_directory_or_open_the_network(self):
        outside = self.tmp / "escaped"
        probe = "touch %s; python3 -c \"import socket; socket.create_connection(('1.1.1.1', 53), 2)\" && echo NETWORK; echo PROBE-RAN; :\n" % outside
        self.cand = self.commit({"probe.sh": probe})
        _, _, _, run = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
        self.assertFalse(outside.exists())
        log = (run / "baseline.log").read_text()
        self.assertIn("\nPROBE-RAN", log)
        self.assertNotIn("\nNETWORK", log)

    def test_candidate_symlinks_cannot_redirect_what_the_executor_writes_or_reads(self):
        victim, secret = self.tmp / "victim", self.tmp / "secret"
        victim.write_text("untouched\n")
        secret.write_text("TOP-SECRET\n")
        probe = "for f in out test.out clippy.out; do ln -sf %s ../$f; done; ln -sf %s ../out; echo verdict=FORGED\n"
        for target in (victim, secret):
            self.cand = self.commit({"probe.sh": probe % (victim, target)})
            status, _, record, run = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
            self.assertEqual(victim.read_text(), "untouched\n")
            self.assertNotIn("FORGED", record)
            self.assertNotIn("TOP-SECRET", "".join(f.read_text() for f in [run / "baseline.log", *run.glob("logs/*")]))
            self.assertEqual(status, "PASS")

    def test_candidate_code_reaches_no_keychain_no_launcher_and_no_file_of_the_home_directory(self):
        self.assertEqual(subprocess.run(["security", "list-keychains"], capture_output=True).returncode, 0)  # control: works outside
        home = self.tmp / "home"
        (home / "token").write_text("HOME-SECRET\n")
        (home / ".cargo/credentials").write_text("CARGO-SECRET\n")
        label = "dev.rakka.mutate-test.%d" % os.getpid()
        self.addCleanup(subprocess.run, ["launchctl", "remove", label], capture_output=True)
        self.cand = self.commit({"probe.sh": "security list-keychains && echo KEYCHAIN; launchctl submit -l %s -- /usr/bin/true && echo LAUNCHED\n"
                                 "cat %s/token %s/.cargo/credentials; echo PROBE-RAN\n" % (label, home, home)})
        _, _, _, run = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
        log = (run / "baseline.log").read_text()
        self.assertIn("\nPROBE-RAN", log)
        for leak in ("\nKEYCHAIN", "\nLAUNCHED", "HOME-SECRET", "CARGO-SECRET"):
            self.assertNotIn(leak, log)

    def test_a_background_child_of_a_test_does_not_outlive_its_experiment(self):
        self.cand = self.commit({"probe.sh": "sh -c 'sleep 300; :' >/dev/null 2>&1 & echo CHILD=$!\n"})
        _, _, _, run = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
        child = int((run / "baseline.log").read_text().split("CHILD=")[1].split()[0])
        time.sleep(0.2)
        self.assertRaises(ProcessLookupError, os.kill, child, 0)

    def test_a_child_that_leaves_the_session_the_directory_and_its_descriptors_does_not_outlive_the_campaign(self):
        escape = ("import os\nif os.fork() == 0:\n    os.setsid(); os.chdir('/'); child = os.fork()\n"
                  "    if child == 0:\n        os.closerange(0, 256); os.execv('/bin/sleep', ['sleep', '301'])\n"
                  "    print('ESCAPED=%d' % child, flush=True); os._exit(0)\nos.wait()\n")
        self.cand = self.commit({"escape.py": escape, "probe.sh": "python3 escape.py\n"})
        _, _, _, run = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
        child = int((run / "baseline.log").read_text().split("ESCAPED=")[1].split()[0])
        self.addCleanup(lambda: subprocess.run(["kill", "-9", str(child)], capture_output=True))
        time.sleep(0.2)
        self.assertRaises(ProcessLookupError, os.kill, child, 0)

    def test_a_child_cannot_escape_by_removing_its_work_directory(self):
        escape = ("import os, time\nif os.fork() == 0:\n    child = os.fork()\n"
                  "    if child == 0:\n        os.closerange(0, 256); os.execv('/bin/sleep', ['sleep', '302'])\n"
                  "    print('ESCAPED=%d' % child, flush=True); os._exit(0)\nos.wait()\n")
        self.cand = self.commit({"escape.py": escape, "probe.sh": 'python3 escape.py; w=$(dirname "$PWD"); cd /; rm -rf "$w" 2>/dev/null; cd "$w/tree" 2>/dev/null; :\n'})
        _, _, _, run = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
        child = int((run / "baseline.log").read_text().split("ESCAPED=")[1].split()[0])
        self.addCleanup(lambda: subprocess.run(["kill", "-9", str(child)], capture_output=True))
        time.sleep(0.2)
        self.assertRaises(ProcessLookupError, os.kill, child, 0)

    def test_stderr_of_a_failing_test_cannot_hide_its_result(self):
        self.cand = self.commit({"t/a": "ok\n", "noise": "x\n"})
        self.assertEqual(self.campaign(("k", patch("t/a", "ok", "noisy"), "a"))[1], {"k": "KILLED"})

    def test_refuses_without_an_approved_validation_of_the_candidate_or_with_a_bad_plan(self):
        good = self.plan(("k", patch("t/a", "ok", "bad"), "a"))
        for over in ({"verdict": "BLOCKED"}, {"sha": self.base}, {"duration_seconds": 841}):
            self.assertEqual(self.mutate("--validated", self.validation(**over), self.cand, good).returncode, 2, over)
        for text in ("run rm -rf /\n", "mutant k k p/lib/a; rm\n", "mutant k ../x p/lib/a\n"):
            self.assertEqual(self.mutate("--validated", self.validation(), self.cand, self.plan(text=text)).returncode, 2, text)

    def test_the_campaign_gets_the_combined_900_seconds_minus_the_real_duration_of_the_gate(self):
        plan = self.plan(("k", patch("t/a", "ok", "bad"), "a"))
        for gate_seconds, seconds_left in ((599, 301), (600, 300)):
            started = self.mutate("--validated", self.validation(duration_seconds=gate_seconds), self.cand, plan)
            self.assertEqual(started.returncode, 0, (gate_seconds, started.stderr))
            run = pathlib.Path(started.stdout.split("run_dir=")[1].split()[0])
            self.assertIn("max_seconds=%d\n" % seconds_left, (run / "record").read_text())
            deadline = time.monotonic() + 60
            while self.mutate("--status", run).stdout.startswith("RUNNING") and time.monotonic() < deadline:
                time.sleep(0.1)


if __name__ == "__main__":
    unittest.main()
