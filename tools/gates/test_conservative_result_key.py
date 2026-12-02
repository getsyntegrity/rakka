"""The stored-result key of the mutant runner is conservative: everything that can flip a verdict is part of it, anything uncertain invalidates it,
and documentation or generated outputs never do. No cargo and no mutants run here: temporary trees and monkeypatching only."""
import os, subprocess, tempfile, unittest, unittest.mock

import mutant_runner as mr
from test_mutant_runner import mini_repo, write


def git(root, *arguments):
    subprocess.run(["git", "-C", root, "-c", "user.email=t@example.org", "-c", "user.name=t", *arguments], check=True, capture_output=True)


def commit_all(root, message="x"):
    git(root, "add", "-A")
    git(root, "commit", "-q", "-m", message)


class ConservativeStoredResultKey(unittest.TestCase):
    def tree(self, root, with_git=True):
        mini_repo(root)
        write(root, "tools/parity/check_divergence.py", "MUTANTS = {}\nTOOL_MUTANTS = {}\nBUILD_TIMEOUT = 900\nREPLAY_TIMEOUT = 900\n")
        write(root, "tools/parity/replay_lib.py", "DEMONSTRATION_RUNS = 2\n")
        write(root, "tools/gates/mutant_runner.py", "# runner\n")
        write(root, "tools/gates/gates.py", "# gates\n")
        write(root, "tools/gates/test_gates.py", "# test\n")
        write(root, "cases/a.jsonl", "{}\n")
        write(root, "rust/app-cases/a.stdout", "x")
        write(root, "Cargo.toml", "[workspace]\n")
        write(root, "Cargo.lock", "")
        write(root, "crates/rakka-actor/Cargo.toml", "[package]\n")
        write(root, "deny.toml", "[licenses]\n")
        write(root, "tools/gates/replay.sh", "#!/bin/sh\n")
        write(root, "tools/parity/clean_replay_evidence.py", 'ENVIRONMENT_PREFIXES = ("CARGO", "LLVM_", "CC", "CXX", "CFLAGS", "LDFLAGS", "SDKROOT", "MACOSX_", "DYLD_", "LD_")\n')
        write(root, "oracle/pom.xml", "<project/>\n")
        write(root, "oracle/src/Main.java", "class Main {}\n")
        write(root, "docs/notes.md", "docs\n")
        if with_git:
            git(root, "init", "-q")
            commit_all(root)

    def keys(self, root):
        return mr.harness_fingerprint(root), mr.crate_fingerprint(root)

    def assert_changes_key(self, root, edit):
        before = self.keys(root)
        edit()
        self.assertNotEqual(before, self.keys(root))

    def test_the_harness_version_was_bumped_so_every_older_result_is_stale(self):
        self.assertGreaterEqual(mr.HARNESS_VERSION, 2)

    def test_the_toolchain_identity_carries_the_full_rustc_cargo_and_rust_anything_identity(self):
        calls = []

        def fake(command):
            calls.append(command)
            return "out of " + " ".join(command)

        with unittest.mock.patch.object(mr, "tool_output", fake):
            identity = mr.toolchain_identity()
        self.assertIn(["rustc", "-vV"], calls)
        self.assertIn(["cargo", "-V"], calls)
        self.assertIn(["rust-anything", "--version"], calls)
        self.assertNotIn(["rustc", "-V"], calls)
        self.assertIn("out of rustc -vV", identity)

    def test_the_rust_anything_executable_content_changes_the_toolchain_identity_and_a_missing_one_is_a_marker(self):
        with tempfile.TemporaryDirectory() as bin_dir:
            executable = os.path.join(bin_dir, "rust-anything")
            write(bin_dir, "rust-anything", "#!/bin/sh\necho v1\n")
            os.chmod(executable, 0o755)
            with unittest.mock.patch.dict(os.environ, {"PATH": bin_dir}):
                first = mr.toolchain_identity()
                write(bin_dir, "rust-anything", "#!/bin/sh\necho v1\n# rebuilt\n")
                os.chmod(executable, 0o755)
                second = mr.toolchain_identity()
                os.remove(executable)
                missing = mr.toolchain_identity()
                self.assertEqual(missing, mr.toolchain_identity())
        self.assertNotEqual(first, second)
        self.assertNotEqual(second, missing)

    def test_every_tracked_oracle_file_changes_the_key(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            self.assert_changes_key(root, lambda: write(root, "oracle/src/Main.java", "class Main { int x; }\n"))
            self.assert_changes_key(root, lambda: write(root, "oracle/pom.xml", "<project>2</project>\n"))

    def test_the_pinned_upstream_commit_changes_the_key(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root, with_git=False)
            git(root, "init", "-q")
            git(root, "update-index", "--add", "--cacheinfo", f"160000,{'a' * 40},upstream/pekko")
            commit_all(root)
            before = mr.harness_fingerprint(root)
            git(root, "update-index", "--add", "--cacheinfo", f"160000,{'b' * 40},upstream/pekko")
            git(root, "commit", "-q", "-m", "bump")
            self.assertNotEqual(before, mr.harness_fingerprint(root))

    def test_a_tree_without_git_changes_the_key_through_an_explicit_marker(self):
        with tempfile.TemporaryDirectory() as with_git, tempfile.TemporaryDirectory() as without_git:
            self.tree(with_git)
            self.tree(without_git, with_git=False)
            self.assertNotEqual(mr.harness_fingerprint(with_git), mr.harness_fingerprint(without_git))
            self.assertEqual(mr.harness_fingerprint(without_git), mr.harness_fingerprint(without_git))

    def test_deny_toml_gate_sources_and_toolchain_pins_change_the_key_but_gate_tests_docs_and_outputs_do_not(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            self.assert_changes_key(root, lambda: write(root, "deny.toml", "[licenses]\nallow = []\n"))
            self.assert_changes_key(root, lambda: write(root, "tools/gates/gates.py", "# gates, stricter\n"))
            self.assert_changes_key(root, lambda: write(root, "rust-toolchain.toml", "[toolchain]\nchannel = \"1.80\"\n"))
            self.assert_changes_key(root, lambda: write(root, ".cargo/config.toml", "[build]\njobs = 1\n"))
            self.assert_changes_key(root, lambda: write(root, "crates/rakka-actor/.cargo/config", "[build]\n"))
            unchanged = self.keys(root)
            write(root, "tools/gates/test_gates.py", "# test, edited\n")
            write(root, "docs/notes.md", "docs, edited\n")
            write(root, "rust/app-cases/replay-report.md", "generated\n")
            write(root, "rust/divergence-reports/m.md", "generated\n")
            self.assertEqual(unchanged, self.keys(root))

    def test_the_timeouts_and_limits_that_can_flip_a_verdict_change_the_key(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            self.assert_changes_key(root, lambda: write(root, "tools/parity/replay_lib.py", "DEMONSTRATION_RUNS = 3\n"))
            self.assert_changes_key(root, lambda: write(root, "tools/parity/check_divergence.py", "MUTANTS = {}\nTOOL_MUTANTS = {}\nBUILD_TIMEOUT = 901\nREPLAY_TIMEOUT = 900\n"))

    def test_the_limits_are_read_from_the_sources_not_duplicated(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            write(root, "tools/parity/replay_lib.py", "DEMONSTRATION_RUNS = 2\nx = run(timeout=60)\n")
            limits = mr.verdict_limits(root)
            self.assertIn("check_divergence.py:BUILD_TIMEOUT=900", limits)
            self.assertIn("replay_lib.py:DEMONSTRATION_RUNS=2", limits)
            self.assertIn("replay_lib.py:timeout=60", limits)

    def test_environment_variables_that_can_change_a_build_or_test_change_the_key_by_hashed_value(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            for name in ("RUSTFLAGS", "CARGO_BUILD_JOBS", "RAKKA_X", "JAVA_HOME", "JDK_JAVA_OPTIONS"):
                with unittest.mock.patch.dict(os.environ, {name: "secret-value-1"}):
                    first = mr.harness_fingerprint(root)
                    self.assertNotIn("secret-value-1", mr.environment_identity(os.environ))
                with unittest.mock.patch.dict(os.environ, {name: "secret-value-2"}):
                    self.assertNotEqual(first, mr.harness_fingerprint(root), name)

    def test_cargo_package_variables_unrelated_variables_and_per_run_bookkeeping_do_not_change_the_key(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            before = mr.harness_fingerprint(root)
            bookkeeping = {"CARGO_PKG_NAME": "x", "UNRELATED_VARIABLE": "y", mr.REPLAY_DEADLINE_ENV: "123", mr.gates.RUN_ID_ENV: "abc"}
            with unittest.mock.patch.dict(os.environ, bookkeeping):
                self.assertEqual(before, mr.harness_fingerprint(root))

    def test_a_file_included_from_outside_the_crate_changes_the_crate_fingerprint(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            write(root, "crates/rakka-actor/src/util/golden_user.rs", 'const G: &str = include_str!("../../../../cases/oracle-only/g.golden");\n')
            write(root, "crates/rakka-actor/tests/uses_recording.rs", 'let r = include_str!("../../../rust/app-cases/si-create-loads.stdout");\n')
            write(root, "crates/rakka-actor/examples/x/ids.rs", 'const I: &str = include_str!(concat!(\n    env!("CARGO_MANIFEST_DIR"),\n    "/../../cases/oracle-ids/e.txt"\n));\n')
            for target in ("cases/oracle-only/g.golden", "rust/app-cases/si-create-loads.stdout", "cases/oracle-ids/e.txt"):
                write(root, target, "one\n")
                before = mr.crate_fingerprint(root)
                write(root, target, "two\n")
                self.assertNotEqual(before, mr.crate_fingerprint(root), target)

    def test_an_include_that_cannot_be_resolved_changes_the_crate_fingerprint_fail_closed(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            before = mr.crate_fingerprint(root)
            write(root, "crates/rakka-actor/src/util/odd.rs", 'const G: &str = include_str!(concat!(env!("OUT_DIR"), "/g.txt"));\n')
            unresolved = mr.crate_fingerprint(root)
            self.assertNotEqual(before, unresolved)
            write(root, "crates/rakka-actor/src/util/odd.rs", 'const G: &str = include_str!("../../../../cases/missing.golden");\n')
            self.assertNotEqual(before, mr.crate_fingerprint(root))
            self.assertNotEqual(unresolved, mr.crate_fingerprint(root))

    def test_the_control_key_follows_the_same_inputs(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            before = mr.control_key(root, mr.harness_fingerprint(root), "rustc 1")
            write(root, "deny.toml", "[licenses]\nallow = []\n")
            self.assertNotEqual(before, mr.control_key(root, mr.harness_fingerprint(root), "rustc 1"))

    def test_the_build_sensitive_prefixes_of_the_clean_replay_evidence_also_change_the_key(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            for name in ("LLVM_PROFILE_FILE", "CC", "CXX", "CFLAGS", "LDFLAGS", "SDKROOT", "MACOSX_DEPLOYMENT_TARGET", "DYLD_LIBRARY_PATH", "LD_LIBRARY_PATH"):
                with unittest.mock.patch.dict(os.environ, {name: "one"}):
                    first = mr.harness_fingerprint(root)
                with unittest.mock.patch.dict(os.environ, {name: "two"}):
                    self.assertNotEqual(first, mr.harness_fingerprint(root), name)

    def test_a_gate_shell_script_changes_the_key(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            self.assert_changes_key(root, lambda: write(root, "tools/gates/replay.sh", "#!/bin/sh\nexit 0\n"))

    def test_the_unresolved_marker_alone_changes_the_crate_fingerprint_while_the_including_file_stays_constant(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root)
            write(root, "crates/rakka-actor/src/util/odd.rs", 'const G: &str = include_str!(concat!(env!("OUT_DIR"), "/g.txt"));\n')
            self.assertTrue(any(entry.endswith(":UNRESOLVED") for entry in mr.external_includes(root)))
            with_marker = mr.crate_fingerprint(root)
            with unittest.mock.patch.object(mr, "external_includes", lambda _root: []):
                self.assertNotEqual(with_marker, mr.crate_fingerprint(root))

    def test_a_git_that_fails_gives_the_git_unavailable_marker(self):
        with tempfile.TemporaryDirectory() as root:
            self.tree(root, with_git=False)
            write(root, ".git", "not a repository\n")
            self.assertEqual(mr.oracle_identity(root), "GIT-UNAVAILABLE")


if __name__ == "__main__":
    unittest.main()
