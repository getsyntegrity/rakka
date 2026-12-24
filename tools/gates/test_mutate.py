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
  *) case $(cat "t/$n") in hung) echo RAKKA_TEST_INFRA_CHILD_TIMEOUT ;; hung_err) echo RAKKA_TEST_INFRA_CHILD_TIMEOUT >&2 ;;
    mangled) echo "note: RAKKA_TEST_INFRA_CHILD_TIMEOUT" ;; prose) echo "the child exceeded its limit of 60s" ;; esac
  echo "test $n ... FAILED"; bad=$((bad + 1)) ;; esac; done
echo "test result: x. $ok passed; $bad failed; 0 ignored; 0 measured; 0 filtered out"; [ $bad = 0 ]
"""
TREE = {"build.sh": 'sh ./probe.sh; grep -qx ok build || { echo "error[E0308]: x"; exit 101; }\n', "probe.sh": ":\n", "build": "ok\n",
        "clippy.sh": 'grep -qx ok lint || { echo "  = note: \\`-D unused-variables\\`"; exit 101; }\n', "lint": "ok\n",
        "t/a": "ok\n", "t/b": "ok\n", "t/other": "ok\n"}
MARKER = "RAKKA_TEST_INFRA_CHILD_TIMEOUT"
# What a test helper does on a child timeout (skills/incremental-mutation-testing), under the real libtest harness.
HARNESS = """
#[test]
fn times_out() { eprintln!("%s"); panic!("the child exceeded its limit"); }
#[test]
#[should_panic(expected = "the child exceeded its limit")]
fn expects_the_timeout() { times_out(); }
""" % MARKER


def patch(name, old, new):
    return "--- a/%s\n+++ b/%s\n@@ -1 +1 @@\n-%s\n+%s\n" % (name, name, old, new)


class HelperProtocolTest(unittest.TestCase):
    def test_the_typed_test_helper_emits_the_engine_timeout_marker(self):
        helper = SCRIPT.parents[1] / "crates/rakka-actor-typed/src/child_process_tests.rs"
        marker = next(l.split("=")[1].split()[0] for l in SCRIPT.read_text().splitlines() if l.startswith("CHILD_TIMEOUT="))
        self.assertEqual(helper.read_text().count('eprintln!("%s");' % marker), 1)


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
        probe = "for f in out test.out test.err clippy.out; do ln -sf %s ../$f; done; ln -sf %s ../out; echo verdict=FORGED\n"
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

    def earlier(self, name, *lines, cand=None):
        record = self.tmp / "state/rakka/mutation" / ("%s-%s" % (cand or self.cand, name)) / "record"
        record.parent.mkdir(parents=True)
        record.write_text("".join(line + "\n" for line in lines))
        return record

    def granted(self, *options):
        """Request one campaign, wait for it to end and return its record."""
        started = self.mutate(*options, "--validated", self.validation(), self.cand, self.plan(("k", patch("t/a", "ok", "bad"), "a")))
        self.assertEqual(started.returncode, 0, started.stderr)
        run = pathlib.Path(started.stdout.split("run_dir=")[1].split()[0])
        deadline = time.monotonic() + 60
        while not (run / "exit-code").exists() and time.monotonic() < deadline:
            time.sleep(0.1)
        return (run / "record").read_text().splitlines()

    def refused(self, *options):
        got = self.mutate(*options, "--validated", self.validation(), self.cand, self.plan(("k", patch("t/a", "ok", "bad"), "a")))
        self.assertEqual(got.returncode, 2, got.stdout + got.stderr)
        return got.stderr

    def test_earlier_campaigns_of_the_candidate_are_charged_cumulatively(self):
        legacy = self.earlier("a", "max_seconds=599", "total_seconds=100")  # no class line: incremental
        self.earlier("b", "class=incremental", "max_seconds=499", "total_seconds=50")
        self.earlier("c", "max_seconds=599", "total_seconds=500", cand=self.base)  # another candidate
        before = legacy.read_text()
        record = self.granted()
        self.assertIn("class=incremental", record)
        self.assertIn("max_seconds=749", record)  # 900 - 1 (gate) - 100 - 50
        self.assertEqual(legacy.read_text(), before)

    def test_an_earlier_run_without_total_seconds_costs_its_whole_budget(self):
        self.earlier("running", "max_seconds=899")
        self.assertIn("earlier campaigns 899s", self.refused())

    def test_an_earlier_record_without_any_duration_costs_the_whole_limit(self):
        self.earlier("broken", "candidate=x")
        self.assertIn("earlier campaigns 900s", self.refused())

    def test_an_extraordinary_campaign_has_its_own_authorization_and_budget(self):
        spent = self.earlier("a", "max_seconds=899", "total_seconds=899")
        self.refused()
        record = self.granted("--extraordinary", "OWNER-1", "300")
        for line in ("class=extraordinary", "authorization=OWNER-1", "budget_seconds=300", "max_seconds=300"):
            self.assertIn(line, record)
        self.assertIn("earlier campaigns 899s", self.refused())  # incremental: unchanged by the extraordinary run
        self.assertEqual(spent.read_text(), "max_seconds=899\ntotal_seconds=899\n")

    def test_a_retry_under_the_same_authorization_is_charged_to_it(self):
        self.earlier("a", "class=extraordinary", "authorization=OWNER-1", "budget_seconds=300", "max_seconds=300", "total_seconds=280")
        self.refused("--extraordinary", "OWNER-1", "300")
        self.assertIn("max_seconds=899", self.granted())  # nor does it consume the incremental budget

    def test_an_extraordinary_campaign_needs_a_reference_and_a_budget(self):
        for options in (("--extraordinary", "", "300"), ("--extraordinary", "OWNER-1", "0"), ("--extraordinary", "OWNER-1", "x"),
                        ("--extraordinary", "OWNER-1")):
            self.refused(*options)
        self.assertFalse((self.tmp / "state").exists())

    def test_a_retry_cannot_change_the_budget_of_its_authorization(self):
        self.assertIn("budget_seconds=300", self.granted("--extraordinary", "OWNER-1", "300"))
        for budget in ("900", "200"):
            self.assertIn("another budget", self.refused("--extraordinary", "OWNER-1", budget))

    def test_a_cheaper_gate_rerun_does_not_recover_time(self):
        self.earlier("a", "validate_seconds=400", "max_seconds=200", "total_seconds=10")
        self.earlier("b", "validate_seconds=100", "max_seconds=90", "total_seconds=10")
        self.earlier("x", "authorization=OWNER-1", "validate_seconds=500", "total_seconds=10")  # not incremental
        self.assertIn("max_seconds=480", self.granted())  # 900 - 400 (largest gate) - 10 - 10

    def test_a_new_commit_does_not_recover_the_budget_of_the_branch(self):
        previous, self.cand = self.cand, self.commit({"note": "z\n"})
        self.earlier("a", "validate_seconds=200", "total_seconds=100", cand=previous)
        self.earlier("b", "max_seconds=599", "total_seconds=500", cand=self.base)  # already integrated: not this branch
        self.assertIn("max_seconds=600", self.granted())  # 900 - 200 (largest gate) - 100

    def test_a_branch_whose_commits_cannot_be_listed_is_refused_before_any_run(self):
        # characterization of the existing `|| die`: a missing commit between BASE and CAND makes rev-list fail (isolated fixture repo)
        middle, self.cand = self.cand, self.commit({"note": "z\n"})
        loose = self.repo / ".git/objects" / middle[:2] / middle[2:]
        loose.chmod(0o644)
        loose.unlink()
        refused = self.refused()
        self.assertIn("cannot list the commits of", refused)
        self.assertFalse(list((self.tmp / "state/rakka/mutation").glob("*-*")))  # no run directory was created

    def test_an_extraordinary_budget_stays_per_candidate(self):
        previous, self.cand = self.cand, self.commit({"note": "z\n"})
        self.earlier("a", "authorization=OWNER-1", "budget_seconds=300", "total_seconds=280", cand=previous)
        self.assertIn("max_seconds=300", self.granted("--extraordinary", "OWNER-1", "300"))

    def test_status_names_the_class_and_the_authorization(self):
        for record, shown in ((["total_seconds=1"], "class=incremental record_sha256="),
                              (["class=extraordinary", "authorization=OWNER-1"], "class=extraordinary authorization=OWNER-1 record_sha256=")):
            run = self.earlier(shown.split()[0], *record, "verdict=PASS").parent
            (run / "exit-code").write_text("0\n")
            got = self.mutate("--status", run).stdout
            self.assertTrue(got.startswith("PASS "), got)
            self.assertIn(" " + shown, got)

    def test_stderr_of_a_failing_test_cannot_hide_its_result(self):
        self.cand = self.commit({"t/a": "ok\n", "noise": "x\n"})
        self.assertEqual(self.campaign(("k", patch("t/a", "ok", "noisy"), "a"))[1], {"k": "KILLED"})

    def test_a_child_timeout_is_a_timeout_and_never_a_detection(self):
        status, found, record, _ = self.campaign(
            ("real", patch("t/a", "ok", "bad"), "a"), ("stdout", patch("t/a", "ok", "hung"), "a"),
            ("stderr", patch("t/a", "ok", "hung_err"), "a"), ("first", patch("t/a", "ok", "hung"), "a p/lib/b"),
            ("prose", patch("t/a", "ok", "prose"), "a"), ("mangled", patch("t/a", "ok", "mangled"), "a"))
        self.assertEqual(found, {"real": "KILLED", "stdout": "TIMEOUT", "stderr": "TIMEOUT", "first": "TIMEOUT",
                                 "prose": "KILLED", "mangled": "ERROR"})
        self.assertEqual(status, "INCOMPLETE")
        self.assertIn("mutants=6 invalid=0 detected=2\n", record)

    def test_a_campaign_with_only_a_kill_and_a_child_timeout_is_incomplete(self):
        status, found, record, _ = self.campaign(("real", patch("t/a", "ok", "bad"), "a"), ("slow", patch("t/a", "ok", "hung"), "a"))
        self.assertEqual((status, found), ("INCOMPLETE", {"real": "KILLED", "slow": "TIMEOUT"}))
        self.assertIn("mutants=2 invalid=0 detected=1\n", record)

    def test_a_child_timeout_survives_a_later_invocation_of_the_same_experiment(self):
        _, found, _, _ = self.campaign(("k", patch("t/a", "ok", "hung"), "a q/lib/other"))
        self.assertEqual(found, {"k": "TIMEOUT"})

    def test_a_child_timeout_in_the_baseline_is_incomplete(self):
        self.cand = self.commit({"t/a": "hung\n"})
        status, found, record, _ = self.campaign(("k", patch("t/other", "ok", "bad"), "a"))
        self.assertEqual((status, found), ("INCOMPLETE", {}))
        self.assertIn("baseline result=FAIL cause=TIMEOUT", record)

    def test_evidence_that_cannot_be_searched_for_a_timeout_is_an_error(self):
        grep = self.tmp / "home/.cargo/bin/grep"  # first on the campaign's PATH; fails only the marker search
        grep.write_text('#!/bin/sh\ncase "$*" in *%s*) exit 2 ;; esac; exec /usr/bin/grep "$@"\n' % MARKER)
        grep.chmod(0o755)
        status, found, _, _ = self.campaign(("k", patch("t/a", "ok", "bad"), "a"))
        self.assertEqual((status, found), ("INCOMPLETE", {}))

    def test_libtest_shows_the_marker_of_a_failing_test_on_stdout_and_drops_that_of_a_passing_one(self):
        source, binary = self.tmp / "harness.rs", self.tmp / "harness"
        source.write_text(HARNESS)
        subprocess.run(["rustc", "--test", "--edition", "2021", "-o", str(binary), str(source)], check=True, capture_output=True)
        run = lambda name: subprocess.run([str(binary), name, "--exact"], env={}, capture_output=True, text=True)
        failed, passed = run("times_out"), run("expects_the_timeout")
        self.assertIn(MARKER, failed.stdout.splitlines())
        self.assertNotEqual(failed.returncode, 0)
        self.assertEqual(passed.returncode, 0)
        self.assertNotIn(MARKER, passed.stdout + passed.stderr)

    def test_refuses_without_an_approved_validation_of_the_candidate_or_with_a_bad_plan(self):
        good = self.plan(("k", patch("t/a", "ok", "bad"), "a"))
        for over in ({"verdict": "BLOCKED"}, {"sha": self.base}, {"duration_seconds": 841}):
            self.assertEqual(self.mutate("--validated", self.validation(**over), self.cand, good).returncode, 2, over)
        for text in ("run rm -rf /\n", "mutant k k p/lib/a; rm\n", "mutant k ../x p/lib/a\n"):
            self.assertEqual(self.mutate("--validated", self.validation(), self.cand, self.plan(text=text)).returncode, 2, text)

    def test_the_campaign_gets_the_combined_900_seconds_minus_the_real_duration_of_the_gate(self):
        plan = self.plan(("k", patch("t/a", "ok", "bad"), "a"))
        for gate_seconds, seconds_left in ((599, 301), (600, 300)):
            # its own state directory: #708 charges the earlier campaigns of a candidate, so a shared one would subtract the first run
            own_state = dict(XDG_STATE_HOME=str(self.tmp / ("state-gate-%d" % gate_seconds)))
            started = self.mutate("--validated", self.validation(duration_seconds=gate_seconds), self.cand, plan, **own_state)
            self.assertEqual(started.returncode, 0, (gate_seconds, started.stderr))
            run = pathlib.Path(started.stdout.split("run_dir=")[1].split()[0])
            self.assertIn("max_seconds=%d\n" % seconds_left, (run / "record").read_text())
            deadline = time.monotonic() + 60
            while self.mutate("--status", run, **own_state).stdout.startswith("RUNNING") and time.monotonic() < deadline:
                time.sleep(0.1)


if __name__ == "__main__":
    unittest.main()
