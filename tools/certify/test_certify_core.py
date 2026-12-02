"""Smoke tests of the certification supervisor's preflight half: constants, run discovery and the `python3.12 -I` relaunch import."""
import os, subprocess, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import certify

LOAD_PROBE = "import importlib.util,sys;s=importlib.util.spec_from_file_location('certify',sys.argv[1]);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);"


class PreflightHalf(unittest.TestCase):
    def test_the_engine_constants_keep_their_values(self):
        self.assertEqual((certify.MIN_FREE_GIB, certify.SAMPLE_SECONDS, certify.POLL_SECONDS, certify.STAGE_TIMEOUT), (30, 60, 2, 1800))
        self.assertEqual(len(certify.SMOKE), 5)
        self.assertRegex("python3 tools/gates/mutant_runner.py", certify.CONCURRENT)
        self.assertEqual(certify.ENGINE_OUTPUTS[0], "rust/app-cases/replay-report.md")

    def test_runs_of_lists_new_and_legacy_run_directories_oldest_first_and_filters_by_sha(self):
        with tempfile.TemporaryDirectory() as root:
            for relative, sha in (("abc/20240101-000000", "a" * 40), ("abc/20240102-000000", "b" * 40), ("20230101-000000", "a" * 40)):
                os.makedirs(os.path.join(root, relative))
                certify.save(os.path.join(root, relative, "state.json"), {"sha": sha})
            os.makedirs(os.path.join(root, "abc", "no-state"))
            original = certify.EVIDENCE_ROOT
            certify.EVIDENCE_ROOT = root
            try:
                self.assertEqual([os.path.relpath(p, root) for p in certify.runs_of()], ["20230101-000000", "abc/20240101-000000", "abc/20240102-000000"])
                self.assertEqual([os.path.basename(p) for p in certify.runs_of("a" * 40)], ["20230101-000000", "20240101-000000"])
                self.assertEqual(certify.latest_run(), os.path.join(root, "abc", "20240102-000000"))
                self.assertIsNone(certify.latest_run("c" * 40))
            finally:
                certify.EVIDENCE_ROOT = original

    def test_the_module_imports_under_isolated_mode_as_the_supervisor_relaunch_does(self):
        done = subprocess.run(["python3.12", "-I", "-B", "-c", LOAD_PROBE + "print(m.is_infrastructure('HARNESS_ERROR','the cases directory is missing: x'))", os.path.join(HERE, "certify.py")],
                              capture_output=True, text=True, cwd=tempfile.gettempdir())
        self.assertEqual((done.returncode, done.stdout.strip()), (0, "True"), done.stderr)

    def test_evidence_home_is_taken_from_the_environment_variable(self):
        env = {**os.environ, "RAKKA_CERTIFICATION_HOME": "/somewhere"}
        done = subprocess.run(["python3.12", "-B", "-c", LOAD_PROBE + "print(m.EVIDENCE_ROOT)", os.path.join(HERE, "certify.py")], capture_output=True, text=True, env=env)
        self.assertEqual(done.stdout.strip(), "/somewhere/runs", done.stderr)


if __name__ == "__main__":
    unittest.main()
