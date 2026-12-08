"""Unit tests of the gate runner's pure decisions: when evidence may be reused, what reaches the console."""
import json, os, tempfile, unittest

import gates


class EvidenceReuse(unittest.TestCase):
    base = dict(command=["cargo", "test"], input_trees={"crates": "aaa"}, toolchain="rustc 1.80", dirty_inputs=False)

    def test_same_inputs_give_the_same_key(self):
        self.assertEqual(gates.evidence_key(**self.base), gates.evidence_key(**self.base))

    def test_each_component_changes_the_key(self):
        reference = gates.evidence_key(**self.base)
        for override in (dict(command=["cargo", "test", "-q"]), dict(input_trees={"crates": "bbb"}), dict(toolchain="rustc 1.81")):
            self.assertNotEqual(reference, gates.evidence_key(**{**self.base, **override}), override)

    def test_uncommitted_edits_in_the_inputs_forbid_reuse(self):
        self.assertIsNone(gates.evidence_key(**{**self.base, "dirty_inputs": True}))


class ConsoleOutput(unittest.TestCase):
    def test_a_passing_gate_prints_one_line_and_no_log(self):
        line = gates.verdict_line("clippy", 0, 12.3, reused=False, log_path="x.log", log_text="lots\nof\noutput")
        self.assertEqual(line, "PASS clippy (12s) log=x.log")

    def test_a_reused_gate_says_so(self):
        self.assertEqual(gates.verdict_line("deny", 0, 0.0, reused=True, log_path="x.log", log_text=""), "PASS deny (reused evidence) log=x.log")

    def test_a_failing_gate_shows_a_bounded_tail_only(self):
        log = "\n".join(f"line {i}" for i in range(1000))
        text = gates.verdict_line("test", 101, 5.0, reused=False, log_path="x.log", log_text=log)
        self.assertTrue(text.startswith("FAIL test exit=101 (5s) log=x.log"))
        self.assertIn("line 999", text)
        self.assertNotIn("line 500", text)
        self.assertLessEqual(len(text), gates.MAX_FAILURE_CHARS + 200)


class DirtyCheckPathspecs(unittest.TestCase):
    def test_only_gates_that_regenerate_files_exclude_them_from_the_dirty_check(self):
        self.assertEqual(gates.status_pathspecs(["crates"], regenerates=()), ["crates"])
        self.assertEqual(gates.status_pathspecs(["crates"], regenerates=("generated",)), ["crates", ":(exclude)generated"])

    def test_with_no_existing_input_there_is_nothing_to_check_instead_of_checking_the_whole_repository(self):
        self.assertIsNone(gates.status_pathspecs([], regenerates=("generated",)))

    def test_the_replay_gate_is_invalidated_by_a_changed_recording(self):
        self.assertIn("rust/app-cases", next(g for g in gates.tier_gates("pr") if g.name == "replay").inputs)


class RecordingsAndRegeneratedFiles(unittest.TestCase):
    def test_a_gate_that_reads_the_recordings_declares_the_report_it_rewrites_so_the_others_can_reuse_evidence(self):
        for gate in gates.tier_gates("milestone"):
            if "rust/app-cases" in gate.inputs:
                self.assertIn("rust/app-cases/replay-report.md", gate.regenerates, gate.name)

    def test_the_fuzz_gates_do_not_depend_on_the_recordings(self):
        fuzz = [g for g in gates.tier_gates("milestone") if g.name.startswith("fuzz-")]
        self.assertTrue(fuzz)
        for gate in fuzz:
            self.assertNotIn("rust/app-cases", gate.inputs, gate.name)


class VerdictLabels(unittest.TestCase):

    def test_the_tier_summary_names_each_non_passing_gate_with_its_verdict(self):
        self.assertEqual(gates.summary_line("milestone", [("test", "INPUTS_CHANGED"), ("clippy", "FAIL")], 12, "abc"),
                         "MILESTONE: INPUTS_CHANGED test, FAIL clippy (12 gates, HEAD abc)")
        self.assertEqual(gates.summary_line("pr", [], 9, "abc"), "PR: all gates passed (9 gates, HEAD abc)")


class BaseArgument(unittest.TestCase):
    def test_a_base_is_still_accepted_from_existing_callers(self):
        self.assertEqual(gates.parse_arguments(["pr", "--base", "origin/feat/x"])["tier"], "pr")

    def test_base_without_a_value_or_followed_by_another_flag_is_a_usage_error_in_every_tier(self):
        for argv in (["pr", "--base"], ["milestone", "--base"], ["fast", "--base"], ["milestone", "--base", "--no-reuse"],
                     ["pr", "--base", "--list"]):
            with self.assertRaises(gates.UsageError, msg=argv):
                gates.parse_arguments(argv)

    def test_a_ref_named_like_a_tier_is_a_value_not_a_second_tier(self):
        parsed = gates.parse_arguments(["--base", "fast", "pr"])
        self.assertEqual(parsed["tier"], "pr")

    def test_the_tier_is_required_and_unique(self):
        for argv in ([], ["fast", "pr"], ["--list"]):
            with self.assertRaises(gates.UsageError, msg=argv):
                gates.parse_arguments(argv)

    def test_main_reports_refused_with_exit_2_and_no_traceback(self):
        import io, contextlib
        for argv in (["milestone", "--base"], ["pr", "--base"], ["milestone", "--base", "--no-reuse"]):
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = gates.main(argv)
            self.assertEqual(code, 2, argv)
            self.assertIn("refused", out.getvalue())


class EvidenceOnlyForTheStateThatRan(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.saved = (gates.GATES_DIR, gates.ROOT, gates.input_state)
        gates.ROOT = self.tmp.name
        gates.GATES_DIR = os.path.join(self.tmp.name, ".gates")
        self.states = []
        gates.input_state = lambda paths, regenerates=(): self.states.pop(0)
        self.gate = gates.Gate("sample", ["true"], ("crates",))

    def tearDown(self):
        gates.GATES_DIR, gates.ROOT, gates.input_state = self.saved
        self.tmp.cleanup()

    def evidence_files(self):
        directory = os.path.join(gates.GATES_DIR, "evidence")
        return os.listdir(directory) if os.path.isdir(directory) else []

    def test_a_pass_is_recorded_for_the_inputs_it_ran_on_when_they_did_not_change(self):
        self.states = [({"crates": "t1"}, False), ({"crates": "t1"}, False)]
        line, code, label = gates.run_gate(self.gate, "rustc 1", True, "head")
        self.assertEqual((code, label), (0, "PASS"))
        (evidence_file,) = self.evidence_files()
        with open(os.path.join(gates.GATES_DIR, "evidence", evidence_file)) as handle:
            self.assertEqual(json.load(handle)["inputs"], {"crates": "t1"})

    def test_when_the_inputs_change_while_the_gate_runs_nothing_is_recorded_and_it_is_not_a_pass(self):
        self.states = [({"crates": "t1"}, False), ({"crates": "t2"}, False)]       # HEAD moved or files were edited during the run
        line, code, label = gates.run_gate(self.gate, "rustc 1", True, "head")
        self.assertEqual(label, "INPUTS_CHANGED")
        self.assertNotEqual(code, 0)
        self.assertTrue(line.startswith("INPUTS_CHANGED sample"), line)
        self.assertEqual(self.evidence_files(), [])

    def test_inputs_that_become_dirty_during_the_run_are_also_a_change(self):
        self.states = [({"crates": "t1"}, False), ({"crates": "t1"}, True)]
        self.assertEqual(gates.run_gate(self.gate, "rustc 1", True, "head")[2], "INPUTS_CHANGED")
        self.assertEqual(self.evidence_files(), [])

    def test_evidence_of_one_state_is_not_reused_for_another_and_the_stable_one_is(self):
        self.states = [({"crates": "t1"}, False), ({"crates": "t1"}, False)]
        gates.run_gate(self.gate, "rustc 1", True, "head")
        self.states = [({"crates": "t2"}, False), ({"crates": "t2"}, False)]
        line, code, label = gates.run_gate(self.gate, "rustc 1", True, "head")      # a different state: the gate runs again
        self.assertNotIn("reused", line)
        self.states = [({"crates": "t2"}, False)]
        line, code, label = gates.run_gate(self.gate, "rustc 1", True, "head")      # the same state: reused, nothing runs
        self.assertIn("reused evidence", line)

    def test_a_failing_gate_stays_a_failure_even_if_its_inputs_changed(self):
        failing = gates.Gate("sample", ["false"], ("crates",))
        self.states = [({"crates": "t1"}, False), ({"crates": "t2"}, False)]
        line, code, label = gates.run_gate(failing, "rustc 1", True, "head")
        self.assertEqual((code, label), (1, "FAIL"))


class MainByItsRealEntry(unittest.TestCase):
    """gates.main() end to end with stub gates: a failing gate never ends in an overall pass."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.saved = (gates.GATES_DIR, gates.ROOT, gates.input_state, gates.git, gates.tier_gates)
        gates.ROOT = self.tmp.name
        gates.GATES_DIR = os.path.join(self.tmp.name, ".gates")
        gates.input_state = lambda paths, regenerates=(): ({}, True)           # dirty: no evidence involved
        gates.git = lambda *arguments: "abc123"

    def tearDown(self):
        gates.GATES_DIR, gates.ROOT, gates.input_state, gates.git, gates.tier_gates = self.saved
        self.tmp.cleanup()

    def run_main(self, exit_code):
        stub = [gates.Gate("fmt", ["true"], ()), gates.Gate("test", [gates.PY, "-c", f"import sys; sys.exit({exit_code})"], ())]
        gates.tier_gates = lambda tier: stub
        import io, contextlib
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = gates.main(["milestone"])
        return code, out.getvalue()

    def test_a_clean_run_is_the_only_overall_pass(self):
        code, output = self.run_main(0)
        self.assertEqual(code, 0)
        self.assertIn("MILESTONE: all gates passed", output)

    def test_a_failing_gate_never_ends_in_a_pass(self):
        code, output = self.run_main(77)
        self.assertEqual(code, 1)
        self.assertIn("MILESTONE: FAIL test", output)

    def test_the_real_command_line_entry_of_the_gate_runner_refuses_bad_usage_without_a_traceback(self):
        import subprocess, sys
        script = os.path.join(self.saved[1], "tools", "gates", "gates.py")
        for arguments, expected in ((["milestone", "--base"], "refused: --base needs a ref"), ([], "refused: expected exactly one tier"),
                                    (["pr", "--base", "--list"], "refused: --base needs a ref")):
            result = subprocess.run([sys.executable, script, *arguments], capture_output=True, text=True, timeout=60)
            self.assertEqual(result.returncode, 2, arguments)
            self.assertIn(expected, result.stdout)
            self.assertNotIn("Traceback", result.stderr)


class Tiers(unittest.TestCase):
    def test_every_existing_mandatory_gate_stays_in_the_pr_tier_and_milestone_adds_to_it(self):
        pr = {g.name for g in gates.tier_gates("pr")}
        for mandatory in ("fmt", "clippy", "test", "deny", "coverage", "replay", "package-check", "python-tests"):
            self.assertIn(mandatory, pr)
        milestone = {g.name for g in gates.tier_gates("milestone")}
        self.assertTrue(pr < milestone)
        self.assertTrue(any(name.startswith("fuzz-") for name in milestone - pr))

    def test_fast_is_a_subset_of_pr(self):
        self.assertTrue({g.name for g in gates.tier_gates("fast")} < {g.name for g in gates.tier_gates("pr")})


if __name__ == "__main__":
    unittest.main()
