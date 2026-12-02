"""Certification mode of the evaluation of a MUTANT (early stop): the evaluation stops at the first failing case that is neither NOT_APPLICABLE, nor an
approved difference, nor NA:Q-CFG-30, and whose causality is confirmed (the unmutated build reproduces Pekko, the mutant does not). Every boundary
(the case lists, the binary executions, the confirmation) is replaced by a fake; no cargo, no real replay."""
import os
import tempfile
import unittest
from unittest import mock

import check_divergence as cd
import replay_lib
from test_fast_kill import make_binary, record_case


def replayed(failures, total=10):
    return replay_lib.ReplayResult(1, total - len(failures), total, list(failures), "### report\n", "", "", None)


class FakeWorld:
    """Fakes for the lists and for the executions that `evaluate` performs per case."""

    def __init__(self, not_applicable=(), approved=(), q_cfg_30=()):
        self.not_applicable, self.approved, self.q_cfg_30 = set(not_applicable), set(approved), set(q_cfg_30)
        self.output_runs, self.confirm_calls = [], []

    def case_outputs(self, binary, case):
        self.output_runs.append(case)
        return ("pekko", "q30" if case in self.q_cfg_30 else "other")

    def evaluate(self, failing, confirmed=(), early=True):
        def confirm(case):
            self.confirm_calls.append(case)
            return case in confirmed
        marks = {case: {"expected_stdout": "x"} for case in self.approved}
        with mock.patch.object(replay_lib, "load_not_applicable", lambda: {case: {} for case in self.not_applicable}), \
                mock.patch.object(replay_lib, "load_approved_differences", lambda: marks), \
                mock.patch.object(replay_lib, "is_approved_output", lambda binary, case, mark, cases_dir=None: case in self.approved), \
                mock.patch.object(replay_lib, "case_outputs", self.case_outputs), \
                mock.patch.object(replay_lib.na_q_cfg_30, "is_q_cfg_30", lambda recorded, produced: produced == "q30"), \
                mock.patch.object(replay_lib, "rejects_explicitly", lambda binary, case: True):
            return replay_lib.evaluate("mutant", replayed(failing), confirm_cause=confirm if early else None)


class EarlyStop(unittest.TestCase):
    def test_it_stops_after_the_first_confirmed_case_and_says_how_many_failing_cases_it_examined(self):
        world = FakeWorld()
        verdict = world.evaluate(["a", "b", "c", "d"], confirmed={"a"})
        self.assertFalse(verdict["ok"])
        self.assertEqual(verdict["applicable_failing"], ["a"])
        self.assertEqual(world.confirm_calls, ["a"])
        self.assertEqual(verdict["early_stop"], (1, 4))
        self.assertIn("early stop after 1 of 4 failing cases", verdict["line"])

    def test_it_goes_on_past_a_case_whose_confirmation_fails(self):
        world = FakeWorld()
        verdict = world.evaluate(["a", "b", "c"], confirmed={"b"})
        self.assertEqual(world.confirm_calls, ["a", "b"])
        self.assertEqual((verdict["applicable_failing"], verdict["early_stop"]), (["b"], (2, 3)))

    def test_an_applicable_divergence_that_is_never_confirmed_does_not_stop_and_the_evaluation_is_exhaustive(self):
        world = FakeWorld()
        verdict = world.evaluate(["a", "b"], confirmed=())
        self.assertEqual(world.confirm_calls, ["a", "b"])
        self.assertNotIn("early_stop", verdict)
        self.assertEqual(verdict["applicable_failing"], ["a", "b"])
        self.assertFalse(verdict["ok"])
        self.assertEqual(verdict["line"], "8/10 applicable + 0 NA:Q-CFG-30 + 0 not applicable (diverge 2)")

    def test_the_exhaustive_fallback_does_not_run_a_case_twice(self):
        world = FakeWorld()
        world.evaluate(["a", "b"], confirmed=())
        self.assertEqual(sorted(world.output_runs), ["a", "b"])

    def test_not_applicable_approved_and_q_cfg_30_cases_are_never_confirmed_and_never_stop(self):
        world = FakeWorld(not_applicable={"na"}, approved={"ok"}, q_cfg_30={"q"})
        verdict = world.evaluate(["na", "ok", "q", "real"], confirmed={"na", "ok", "q", "real"})
        self.assertEqual(world.confirm_calls, ["real"])
        self.assertEqual(verdict["early_stop"], (4, 4))
        self.assertEqual(verdict["applicable_failing"], ["real"])

    def test_without_the_confirmation_parameter_the_evaluation_is_exhaustive_as_before(self):
        world = FakeWorld()
        verdict = world.evaluate(["a", "b"], confirmed={"a"}, early=False)
        self.assertEqual((world.confirm_calls, verdict["applicable_failing"]), ([], ["a", "b"]))
        self.assertNotIn("early_stop", verdict)

    def test_a_replay_that_passes_everything_is_not_stopped(self):
        verdict = FakeWorld().evaluate([], confirmed=())
        self.assertTrue(verdict["ok"])
        self.assertNotIn("early_stop", verdict)

    def test_the_stale_list_checks_still_run_when_it_stops(self):
        world = FakeWorld(not_applicable={"na-not-failing"})
        verdict = world.evaluate(["a"], confirmed={"a"})
        self.assertTrue(any("stale list" in problem for problem in verdict["na_problems"]))

    def test_the_control_evaluation_accounts_for_every_failing_case(self):
        verdict = FakeWorld().evaluate(["a", "b", "c"], confirmed={"a"}, early=False)
        self.assertEqual(verdict["applicable_failing"], ["a", "b", "c"])


class MutantFullReplayPath(unittest.TestCase):
    def verdict(self, control, confirmations, failing=("a", "b")):
        replayed_result = replayed(failing)
        runs = []

        def diverges(mutant, ctl, case):
            runs.append((mutant, ctl, case))
            return confirmations.get(case, False)
        with mock.patch.object(cd, "replay", lambda binary: replayed_result), \
                mock.patch.object(cd, "publish_mutant_report", lambda name, path, text: runs.append(path)), \
                mock.patch.object(cd, "write_killers", lambda name, cases: runs.append(("killers", list(cases)))), \
                mock.patch.object(cd, "record_provenance", lambda *a: None), \
                mock.patch.object(replay_lib, "diverges_only_in_mutant", diverges), \
                mock.patch.object(replay_lib, "case_outputs", lambda b, c: (b"p", b"o")), \
                mock.patch.object(replay_lib, "load_not_applicable", dict), \
                mock.patch.object(replay_lib, "load_approved_differences", dict):
            return cd.full_replay_verdict("mutant-bin", "a-mutant", control=control), runs

    def test_a_confirmed_divergence_is_detected_with_the_early_stop_in_the_line_the_path_and_only_confirmed_killers(self):
        (outcome, _passed, _total, line), runs = self.verdict("control-bin", {"b": True})
        self.assertEqual(outcome, cd.DETECTED)
        self.assertIn("early stop after 2 of 2 failing cases", line)
        self.assertIn(("mutant-bin", "control-bin", "b"), runs)
        paths = [run for run in runs if isinstance(run, str)]
        self.assertIn("full-replay (early stop after 2 of 2 failing cases)", paths[0])
        self.assertIn(("killers", ["b"]), runs)

    def test_an_unconfirmed_divergence_is_judged_by_the_exhaustive_semantics_not_by_the_early_stop(self):
        (outcome, _passed, _total, line), _runs = self.verdict("control-bin", {})
        self.assertEqual(outcome, cd.DETECTED)
        self.assertNotIn("early stop", line)

    def test_without_a_control_the_mutant_path_is_exhaustive(self):
        (_outcome, _passed, _total, line), runs = self.verdict(None, {"a": True})
        self.assertNotIn("early stop", line)
        self.assertFalse([run for run in runs if isinstance(run, tuple) and len(run) == 3])


class ConfirmationTimeout(unittest.TestCase):
    def test_a_confirmation_that_times_out_is_not_a_confirmation(self):
        with tempfile.TemporaryDirectory() as directory:
            cases = os.path.join(directory, "cases")
            os.makedirs(cases)
            record_case(cases, "c1", "pekko")
            control = make_binary(directory, "control", 'printf "pekko"')
            hanging_mutant = make_binary(directory, "mutant", "sleep 5")
            self.assertFalse(replay_lib.diverges_only_in_mutant(hanging_mutant, control, "c1", cases, 1))


if __name__ == "__main__":
    unittest.main()
