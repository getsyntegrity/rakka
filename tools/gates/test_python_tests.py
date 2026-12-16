"""The runner of the tools' Python tests: every test file is run or excluded with a reason, and a failure or an empty suite is never a pass."""
import contextlib, glob, io, os, subprocess, unittest
from unittest import mock

import gates
import python_tests


class Selection(unittest.TestCase):
    def test_every_test_file_of_the_suites_runs(self):
        run = {f"{suite}/{module}.py" for suite in python_tests.SUITES for module in python_tests.test_modules(suite)}
        present = {os.path.relpath(path, gates.ROOT) for path in glob.glob(os.path.join(gates.ROOT, "tools", "**", "test_*.py"), recursive=True)}
        self.assertEqual(run, present)
        self.assertIn("tools/parity/test_coverage_matches_recordings.py", run)

    def test_no_listed_suite_is_empty(self):
        self.assertEqual([suite for suite in python_tests.SUITES if not python_tests.test_modules(suite)], [])


class Running(unittest.TestCase):
    def run_main(self, exit_codes, modules=("test_a",)):
        calls, codes = [], list(exit_codes)
        def fake(command, **options):
            calls.append((command, options))
            return subprocess.CompletedProcess(command, codes.pop(0))
        with mock.patch.object(python_tests.subprocess, "run", fake), mock.patch.object(python_tests, "test_modules", return_value=list(modules)), \
                contextlib.redirect_stdout(io.StringIO()):
            return python_tests.main(), calls

    def test_each_suite_runs_in_its_own_directory(self):
        code, calls = self.run_main([0, 0, 0, 0, 0])
        self.assertEqual(code, 0)
        self.assertEqual([options["cwd"] for _command, options in calls], [os.path.join(gates.ROOT, suite) for suite in python_tests.SUITES])
        for command, options in calls:
            self.assertEqual(command[1:], ["-m", "unittest", "test_a"])

    def test_a_failing_suite_fails_the_run_and_the_others_still_run(self):
        code, calls = self.run_main([1, 0, 0, 0, 0])
        self.assertEqual((code, len(calls)), (1, 5))

    def test_a_suite_with_no_test_file_is_a_failure_and_never_runs_a_discovery(self):
        code, calls = self.run_main([], modules=())
        self.assertEqual((code, calls), (1, []))


if __name__ == "__main__":
    unittest.main()
