"""Abort path of the supervisor with a stub engine (no mutant, no cargo, no rust-anything). The pure-logic tests live in test_certify.py."""
import json, os, subprocess, sys, tempfile, textwrap, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c

SIGNATURE = "error: couldn't read `/var/T/pekko-mutants-1-x/mailbox-queue-is-lifo/rakka-actor/../../cases/oracle-ids/event-bus.txt`: No such file or directory (os error 2)"


STUB_ENGINE = textwrap.dedent('''
    import json, os, sys, time
    d = os.path.join(".gates", "mutants", "runs", "r1"); os.makedirs(d)
    rows = {"a-mutant": ["DETECTED", None, None, "fast-kill"], "b-mutant": ["BUILD_ERROR", None, None, %r]}
    for n, row in rows.items():
        json.dump({"mutants": {n: row}}, open(os.path.join(d, n + ".json"), "w"))
    time.sleep(30)
''' % SIGNATURE)


class AbortPath(unittest.TestCase):
    def test_a_proven_infrastructure_failure_stops_the_engine_and_is_never_a_pass_or_a_detection(self):
        with tempfile.TemporaryDirectory() as tmp:
            wt, evidence = os.path.join(tmp, "wt"), os.path.join(tmp, "ev")
            os.makedirs(os.path.join(wt, "tools", "gates")), os.makedirs(os.path.join(evidence, "preserved"))
            open(os.path.join(wt, "tools", "gates", "mutant_runner.py"), "w").write(STUB_ENGINE)
            c.save(os.path.join(evidence, "state.json"), {"worktree": wt, "sha": "s" * 40, "pekko": "p", "engine_id": "e", "rustc": "r", "total": 2, "stages": {}})
            c.save(os.path.join(evidence, "registry.json"), {"a-mutant": "crates/rakka-actor/src/x/a.rs", "b-mutant": "crates/rakka-actor/src/y/b.rs"})
            old = c.POLL_SECONDS
            c.POLL_SECONDS = 0.05
            try:
                s = c.Supervisor(evidence)
                code, aborted = s.stage_d()
                verdict = s.report("ABORTED_INFRASTRUCTURE" if aborted else "CAMPAIGN", code, aborted)
            finally:
                c.POLL_SECONDS = old
            self.assertTrue(aborted)
            self.assertIn(code, (143, -15))
            self.assertEqual(verdict, "ABORTED_INFRASTRUCTURE")
            report = json.load(open(os.path.join(evidence, "report.json")))
            self.assertEqual(report["counts_this_run"]["DETECTED"], 1)
            self.assertEqual(report["counts_this_run"]["BUILD_ERROR"], 1)
            self.assertEqual(report["not_run"], 0)
            self.assertIn("OPEN", report["q_x_23"])
            self.assertIn("b-mutant", report["failure"])


class CommandLine(unittest.TestCase):
    def test_usage_and_status_run_under_isolated_mode_and_touch_only_the_given_evidence_home(self):
        script = os.path.join(os.path.dirname(os.path.abspath(__file__)), "certify.py")
        with tempfile.TemporaryDirectory() as home:
            env = {**os.environ, "RAKKA_CERTIFICATION_HOME": home}
            usage = subprocess.run(["python3.12", "-I", "-B", script, "--help"], capture_output=True, text=True, env=env, cwd=home)
            self.assertEqual(usage.returncode, 2, usage.stderr)
            self.assertIn("certify.py check", usage.stdout)
            status = subprocess.run(["python3.12", "-I", "-B", script, "status"], capture_output=True, text=True, env=env, cwd=home)
            self.assertEqual((status.returncode, status.stdout.strip()), (1, "no run found"), status.stderr)
            self.assertEqual(os.listdir(home), ["runs"])


if __name__ == "__main__":
    unittest.main()
