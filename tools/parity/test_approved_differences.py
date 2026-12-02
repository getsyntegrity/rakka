"""cases/approved-differences.tsv: a recorded case where Rakka is allowed to print something else than Pekko, case by case.
The case still runs and its recording stays; only the exact approved output is accepted, and a mark that is not needed fails."""
import contextlib, csv, os, re, stat, tempfile, unittest

import replay_lib as lib
import replay_subset as subset

PEKKO, APPROVED = "secret abc", "secret <env variable>"
HEADER = "case\tdecision\tlink\texpected_stdout\n"


class ApprovedDifference(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = self.tmp.name
        recordings = os.path.join(root, "rust", "app-cases")
        os.makedirs(recordings)
        os.makedirs(os.path.join(root, "cases"))
        self.write("cases/not-applicable.tsv", "case\treason\tdecision\tlink\n")
        for case in ("co-hidden", "co-plain"):
            self.write(f"rust/app-cases/{case}.toml", 'bin.name = "x"\nargs = []\nenv.add.SHOWN = "<env variable>"\nstatus.code = 0\n')
            self.write(f"rust/app-cases/{case}.stdin", "input")
            self.write(f"rust/app-cases/{case}.stdout", PEKKO + "\n")
        self.mark("co-hidden", APPROVED)
        self.saved = (lib.ROOT, lib.NA_FILE)
        lib.ROOT, lib.NA_FILE = root, os.path.join(root, "cases", "not-applicable.tsv")

    def tearDown(self):
        lib.ROOT, lib.NA_FILE = self.saved
        self.tmp.cleanup()

    def write(self, relative, text):
        with open(os.path.join(self.tmp.name, relative), "w") as out:
            out.write(text)

    def mark(self, case, expected):
        self.write("cases/approved-differences.tsv", HEADER + f"{case}\tQ-CFG-37\tdocs/evidence/x.md\t{expected}\n")

    def binary(self, script):
        """A parity binary that prints `script`; `$SHOWN` is only set by the environment of the recording."""
        path = os.path.join(self.tmp.name, "parity")
        self.write("parity", f"#!/bin/sh\n{script}\n")
        os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)
        return path

    def evaluate(self, script, failing=("co-hidden",)):
        result = lib.ReplayResult(1 if failing else 0, 2 - len(failing), 2, list(failing), None, "", "", None)
        return lib.evaluate(self.binary(script), result)

    def test_the_exact_approved_output_is_reported_apart_and_is_neither_a_pass_nor_a_divergence(self):
        verdict = self.evaluate('echo "secret $SHOWN"')
        self.assertEqual((verdict["ok"], verdict["approved"], verdict["passed"], verdict["total"]), (True, ["co-hidden"], 1, 1))
        self.assertEqual(verdict["line"], "1/1 applicable + 0 NA:Q-CFG-30 + 0 not applicable + 1 approved difference (diverge 0)")

    def test_any_other_output_of_a_marked_case_still_diverges(self):
        for script in ('echo "secret hidden"', 'echo "secret $SHOWN"; echo more', 'echo "secret $SHOWN"; exit 3'):
            verdict = self.evaluate(script)
            self.assertEqual((verdict["ok"], verdict["approved"], verdict["applicable_failing"]), (False, [], ["co-hidden"]), script)

    def test_the_approved_output_with_another_stderr_than_the_recording_still_diverges(self):
        verdict = self.evaluate('echo "secret $SHOWN"; echo leaked >&2')
        self.assertEqual((verdict["ok"], verdict["approved"], verdict["applicable_failing"]), (False, [], ["co-hidden"]))

    def test_the_recorded_stderr_is_the_one_expected(self):
        self.write("rust/app-cases/co-hidden.stderr", "warned\n")
        self.assertEqual(self.evaluate('echo "secret $SHOWN"; echo warned >&2')["approved"], ["co-hidden"])
        self.assertEqual(self.evaluate('echo "secret $SHOWN"')["approved"], [])

    def test_a_case_marked_twice_is_an_error(self):
        row = f"co-hidden\tQ-CFG-37\tdocs/evidence/x.md\t{APPROVED}\n"
        self.write("cases/approved-differences.tsv", HEADER + row + row)
        with self.assertRaisesRegex(AssertionError, "co-hidden"):
            lib.load_approved_differences()

    def test_a_case_listed_twice_as_not_applicable_is_an_error(self):
        row = "co-plain\treason\tQ-X-17\tdocs/x.md\n"
        self.write("cases/not-applicable.tsv", "case\treason\tdecision\tlink\n" + row + row)
        with self.assertRaisesRegex(AssertionError, "co-plain"):
            lib.load_not_applicable()

    def test_a_case_in_both_lists_is_an_error(self):
        self.write("cases/not-applicable.tsv", "case\treason\tdecision\tlink\nco-hidden\treason\tQ-X-17\tdocs/x.md\n")
        with self.assertRaisesRegex(AssertionError, "co-hidden"):
            lib.load_approved_differences()

    def test_a_mark_on_a_case_that_matches_pekko_is_stale_and_fails(self):
        verdict = self.evaluate(f'echo "{PEKKO}"', failing=())
        self.assertFalse(verdict["ok"])
        self.assertIn("stale", verdict["na_problems"][0])

    def test_a_mark_that_approves_what_pekko_printed_is_unnecessary_and_fails(self):
        self.mark("co-hidden", PEKKO)
        self.assertFalse(self.evaluate(f'echo "{PEKKO}"')["ok"])

    def test_the_mark_covers_only_its_own_case(self):
        verdict = self.evaluate('echo "secret $SHOWN"', failing=("co-hidden", "co-plain"))
        self.assertEqual((verdict["ok"], verdict["applicable_failing"]), (False, ["co-plain"]))

    def test_the_approved_output_is_not_a_confirmed_divergence_of_a_mutant_and_another_output_is(self):
        saved = lib.run_replay
        lib.run_replay = lambda binary, timeout, case=None: lib.ReplayResult(1, 0, 1, [case], None, "", "", None)
        try:
            self.assertFalse(lib.confirm_applicable_divergence(self.binary('echo "secret $SHOWN"'), "co-hidden").confirmed)
            self.assertTrue(lib.confirm_applicable_divergence(self.binary('echo "other"'), "co-hidden").confirmed)
        finally:
            lib.run_replay = saved

    def test_the_subset_replay_judges_a_marked_case_the_same_way(self):
        for script, ok, approved in (('echo "secret $SHOWN"', True, ["co-hidden"]), ('echo other', False, [])):
            verdict = subset.classify(self.binary(script), self.tmp.name, {"co-hidden"}, 0, 1, ["co-hidden"])
            self.assertEqual((verdict["ok"], verdict["approved"]), (ok, approved))


class TheRepositoryMarks(unittest.TestCase):
    def test_the_list_starts_with_its_header_line(self):
        # a header that is not exactly this would hide the first mark from the readers
        with open(os.path.join(lib.ROOT, "cases", "approved-differences.tsv"), encoding="utf-8") as marks:
            self.assertEqual(marks.readline(), HEADER)

    def test_the_approved_set_is_exactly_the_cases_of_the_authorised_decisions(self):
        marks = lib.load_approved_differences()
        self.assertEqual({case: mark["decision"] for case, mark in marks.items()},
                         {"co-0051": "Q-CFG-37", "co-0053": "Q-CFG-37", "co-0054": "Q-CFG-37",
                          "co-0064": "Q-CFG-39", "co-0065": "Q-CFG-39",
                          "sc-0022": "Q-SCH-6", "sc-0023": "Q-SCH-6", "sc-0024": "Q-SCH-7"})

    def test_each_approved_text_differs_from_the_recording_only_by_hidden_environment_values(self):
        # a hidden value stands for one recorded value (no quote, comma or bracket) that holds RAKKA_ENV_TEXT = abc
        held = r'(?:<env variable>|[^",\[\]{}() ]*abc[^",\[\]{}() ]*)'
        for case, mark in lib.load_approved_differences().items():
            if not mark["decision"].startswith("Q-CFG-"):
                continue  # the scheduler cases (Q-SCH-6, Q-SCH-7) differ in the whole outcome, not in hidden values
            with open(os.path.join(lib.ROOT, "rust", "app-cases", case + ".stdout"), encoding="utf-8") as recorded:
                pekko = recorded.read()
            parts = (mark["expected_stdout"] + "\n").split("<env variable>")
            self.assertGreater(len(parts), 1, case)
            self.assertRegex(pekko, r"\A" + held.join(re.escape(part) for part in parts) + r"\Z", case)

    def test_every_mark_names_a_recorded_case_a_registered_decision_and_an_existing_document(self):
        with open(os.path.join(lib.ROOT, "docs", "decisions", "register.tsv"), encoding="utf-8") as register:
            decisions = {line.split("\t")[0] for line in register}
        for case, mark in lib.load_approved_differences().items():
            recording = os.path.join(lib.ROOT, "rust", "app-cases", case + ".stdout")
            with open(recording, encoding="utf-8") as recorded:
                self.assertNotEqual(recorded.read(), mark["expected_stdout"] + "\n", case)
            self.assertIn(mark["decision"], decisions, case)
            self.assertTrue(os.path.isfile(os.path.join(lib.ROOT, mark["link"])), case)


if __name__ == "__main__":
    unittest.main()
