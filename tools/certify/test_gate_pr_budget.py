"""The duration gate_pr records is what scripts/mutate subtracts from the PR budget: it must be the real work of a certification."""
import os, subprocess, tempfile, unittest
from unittest import mock

import _common as c
import gate_pr


class RecordedDuration(unittest.TestCase):
    def test_every_certification_is_cold_runs_every_gate_and_counts_the_preparation(self):
        commands = []

        def fake_run(command, **options):
            commands.append(command)
            return subprocess.CompletedProcess(command, 0, stdout="abc\n")

        with tempfile.TemporaryDirectory() as evidence:
            c.save(os.path.join(evidence, "state.json"), {"sha": "abc", "worktree": evidence, "branch": "b", "requested_at": 1000.0})
            with mock.patch.object(gate_pr.subprocess, "run", fake_run), mock.patch.object(gate_pr.time, "time", return_value=1100.0), mock.patch.object(gate_pr, "not_disposable", return_value=None), \
                    mock.patch.object(c, "git", lambda wt, *a: subprocess.CompletedProcess(a, 0, stdout="abc" if a[0] == "rev-parse" else "")):
                gate_pr.run_gate(evidence)
            state = c.load(os.path.join(evidence, "state.json"))
        # a warm target/ would make a second run of the same SHA look cheaper than a certification
        self.assertEqual(commands[:2], [["cargo", "clean"], ["python3.12", "tools/gates/gates.py", "pr", "--no-reuse"]])
        self.assertEqual(state["duration_seconds"], 100)


class BudgetTiers(unittest.TestCase):
    """300 s is the optimization target, 600 s the operative budget, 900 s the absolute maximum (Owner 2026-12-09)."""

    def certify(self, seconds):
        fake_run = lambda command, **options: subprocess.CompletedProcess(command, 0, stdout="abc\n")
        with tempfile.TemporaryDirectory() as evidence:
            c.save(os.path.join(evidence, "state.json"), {"sha": "abc", "worktree": evidence, "branch": "b", "requested_at": 1000.0})
            with mock.patch.object(gate_pr.subprocess, "run", fake_run), mock.patch.object(gate_pr.time, "time", return_value=1000.0 + seconds), mock.patch.object(gate_pr, "not_disposable", return_value=None), \
                    mock.patch.object(c, "git", lambda wt, *a: subprocess.CompletedProcess(a, 0, stdout="abc" if a[0] == "rev-parse" else "")):
                gate_pr.run_gate(evidence)
            return c.load(os.path.join(evidence, "state.json"))

    def test_within_the_target_nothing_is_reported(self):
        for seconds in (250, 300):
            with self.subTest(seconds=seconds):
                state = self.certify(seconds)
                self.assertEqual((state["verdict"], state["notes"]), ("APPROVED", []))

    def test_between_target_and_operative_budget_it_is_approved_with_only_the_target_note(self):
        for seconds in (301, 450, 600):
            with self.subTest(seconds=seconds):
                state = self.certify(seconds)
                self.assertEqual(state["verdict"], "APPROVED")
                self.assertEqual(len(state["notes"]), 1, state["notes"])
                self.assertIn("300 s optimization target", state["notes"][0])
                self.assertNotIn("Owner", state["notes"][0])

    def test_above_the_operative_budget_it_is_blocked_unless_the_owner_grants_an_explicit_exception(self):
        for seconds in (601, 700, 900):
            with self.subTest(seconds=seconds):
                state = self.certify(seconds)
                self.assertEqual(state["verdict"], "BLOCKED")
                text = " | ".join(state["notes"])
                self.assertIn("600 s operative budget", text)
                self.assertIn("Owner's explicit exception", text)

    def test_above_the_absolute_maximum_the_gate_is_blocked(self):
        for seconds in (901, 1200):
            with self.subTest(seconds=seconds):
                state = self.certify(seconds)
                self.assertEqual(state["verdict"], "BLOCKED")
                self.assertIn("900 s absolute maximum", " | ".join(state["notes"]))


if __name__ == "__main__":
    unittest.main()
