"""gate_pr runs `cargo clean`: it may only ever do so in a throwaway certification worktree."""
import os, subprocess, tempfile, unittest
from unittest import mock

import _common as c
import gate_pr

SHA = "0123456789abcdef"


class OnlyDisposableWorktrees(unittest.TestCase):
    def refusal(self, name, linked, symlinked_target=False, top=None):
        with tempfile.TemporaryDirectory() as base:
            wt = os.path.join(base, name)
            os.makedirs(wt)
            if symlinked_target:
                os.symlink(base, os.path.join(wt, "target"))
            dirs = ("/repo/.git/worktrees/x\n" if linked else "/repo/.git\n") + f"/repo/.git\n{os.path.realpath(top or wt)}\n"
            with mock.patch.object(c, "git", lambda _wt, *a: subprocess.CompletedProcess(a, 0, stdout=dirs)):
                return gate_pr.not_disposable(os.path.realpath(wt), SHA)

    def test_accepts_the_dedicated_linked_worktree(self):
        self.assertIsNone(self.refusal("rakka-cert-0123456789ab", linked=True))

    def test_refuses_anything_else(self):
        self.assertTrue(self.refusal("rakka", linked=True))
        self.assertTrue(self.refusal("rakka-cert-0123456789ab", linked=False))
        self.assertTrue(self.refusal("rakka-cert-0123456789ab", linked=True, symlinked_target=True))
        self.assertTrue(self.refusal("rakka-cert-0123456789ab", linked=True, top="/some/checkout"))


class TargetStaysInside(unittest.TestCase):
    def test_clean_and_gates_cannot_be_redirected_to_a_shared_target(self):
        targets = []

        def fake_run(command, **options):
            if command[0] in ("cargo", "python3.12") and "env" in options:
                env = options["env"]
                targets.append((env["CARGO_TARGET_DIR"], env["CARGO_BUILD_BUILD_DIR"], env.get("CARGO_LLVM_COV_TARGET_DIR")))
            return subprocess.CompletedProcess(command, 0, stdout="abc\n")

        with tempfile.TemporaryDirectory() as evidence:
            c.save(os.path.join(evidence, "state.json"), {"sha": "abc", "worktree": evidence, "branch": "b"})
            with mock.patch.dict(os.environ, {"CARGO_TARGET_DIR": "/shared", "CARGO_BUILD_BUILD_DIR": "/shared", "CARGO_LLVM_COV_TARGET_DIR": "/shared"}), mock.patch.object(gate_pr.subprocess, "run", fake_run), mock.patch.object(gate_pr, "not_disposable", return_value=None), \
                    mock.patch.object(c, "git", lambda wt, *a: subprocess.CompletedProcess(a, 0, stdout="abc")):
                gate_pr.run_gate(evidence)
            inside = os.path.join(evidence, "target")
            self.assertEqual(targets, [(inside, inside, None)] * 2)

    def test_the_internal_run_entry_point_refuses_too(self):
        commands = []
        with tempfile.TemporaryDirectory() as evidence:
            c.save(os.path.join(evidence, "state.json"), {"sha": "abc", "worktree": evidence, "branch": "b"})
            with mock.patch.object(gate_pr.subprocess, "run", lambda command, **o: commands.append(command)), \
                    mock.patch.object(gate_pr, "not_disposable", return_value="a development checkout"):
                self.assertEqual(gate_pr.run_gate(evidence), 1)
            self.assertEqual(c.load(os.path.join(evidence, "state.json"))["verdict"], "BLOCKED")
        self.assertEqual(commands, [])


if __name__ == "__main__":
    unittest.main()
