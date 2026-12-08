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


if __name__ == "__main__":
    unittest.main()
