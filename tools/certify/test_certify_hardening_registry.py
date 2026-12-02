"""Integrity of registry.json (F1-HARDENING item 5): its sha256 is recorded in state.json at start; at report time it is recomputed and compared, and its id set is compared with the
engine's own mutant list. Any difference or unreadable file makes the final verdict INCONSISTENT. Stub engine: no mutant, no cargo."""
import json, os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c
import certify_logic as logic
import test_certify_abort_policy as base

ALL_DETECTED = [base.step(n, "DETECTED") for n in ("a-mutant", "b-mutant", "c-mutant")]


def run_dir(tmp):
    return base.stage_run(tmp, "r", ALL_DETECTED, 0, summary=base.SUMMARY_LINE)


def worktree_of(evidence):
    return c.load(os.path.join(evidence, "state.json"))["worktree"]


def problems_of(evidence):
    return json.load(open(os.path.join(evidence, "report.json")))["registry_problems"]


class RegistryIntegrityInTheReport(unittest.TestCase):
    def test_an_untouched_registry_that_matches_the_engine_still_certifies(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            self.assertEqual(base.drive(evidence)[3], "CERTIFIED")
            self.assertEqual(problems_of(evidence), [])

    def test_a_registry_changed_between_start_and_report_is_inconsistent_even_with_the_same_ids(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            registry = c.load(os.path.join(evidence, "registry.json"))
            registry["a-mutant"] = "crates/rakka-actor/src/elsewhere/a.rs"          # same ids, another path
            c.save(os.path.join(evidence, "registry.json"), registry)
            self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")
            self.assertTrue(any("changed" in p for p in problems_of(evidence)), problems_of(evidence))

    def test_a_registry_with_a_removed_mutant_is_inconsistent(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            registry = c.load(os.path.join(evidence, "registry.json"))
            del registry["c-mutant"]
            c.save(os.path.join(evidence, "registry.json"), registry)
            self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")

    def test_a_truncated_registry_is_inconsistent_and_does_not_crash_the_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            with open(os.path.join(evidence, "registry.json"), "w") as f:
                f.write('{"a-mutant": "crates/rakka-actor/src/x/a')
            self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")
            self.assertTrue(any("changed" in p for p in problems_of(evidence)), problems_of(evidence))

    def test_a_missing_registry_is_inconsistent(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            os.remove(os.path.join(evidence, "registry.json"))
            self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")
            self.assertTrue(any("unreadable" in p for p in problems_of(evidence)), problems_of(evidence))

    def test_a_state_without_the_recorded_hash_is_inconsistent(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            state = c.load(os.path.join(evidence, "state.json"))
            del state["registry_sha256"]
            c.save(os.path.join(evidence, "state.json"), state)
            self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")
            self.assertTrue(any("records no" in p for p in problems_of(evidence)), problems_of(evidence))

    def test_ids_that_differ_from_the_engines_own_mutant_list_are_inconsistent(self):
        for engine_ids, label in ((["a-mutant", "b-mutant"], "engine lacks one"), (["a-mutant", "b-mutant", "c-mutant", "d-mutant"], "engine has one more")):
            with self.subTest(label), tempfile.TemporaryDirectory() as tmp:
                evidence = run_dir(tmp)
                base.write_engine_catalog(worktree_of(evidence), engine_ids)
                self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")
                self.assertTrue(any("engine" in p for p in problems_of(evidence)), problems_of(evidence))

    def test_an_engine_mutant_list_that_cannot_be_read_is_inconsistent(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp)
            os.remove(os.path.join(worktree_of(evidence), "tools", "parity", "check_divergence.py"))
            self.assertEqual(base.drive(evidence)[3], "INCONSISTENT")
            self.assertTrue(any("cannot be read" in p for p in problems_of(evidence)), problems_of(evidence))


class RegistryProblemsFunction(unittest.TestCase):
    def test_no_problem_when_hash_and_ids_agree(self):
        self.assertEqual(logic.registry_problems("h", "h", {"a", "b"}, {"a", "b"}), [])

    def test_each_defect_is_named(self):
        self.assertTrue(any("unreadable" in p for p in logic.registry_problems("h", None, {"a"}, {"a"})))
        self.assertTrue(any("records no" in p for p in logic.registry_problems(None, "h", {"a"}, {"a"})))
        self.assertTrue(any("changed" in p for p in logic.registry_problems("h", "other", {"a"}, {"a"})))
        self.assertTrue(any("cannot be read" in p for p in logic.registry_problems("h", "h", {"a"}, None)))
        differs = logic.registry_problems("h", "h", {"a", "b"}, {"a", "c"})
        self.assertTrue(any("only in the registry: ['b']" in p and "only in the engine: ['c']" in p for p in differs), differs)


class RegistryHashRecordedAtStart(unittest.TestCase):
    def test_the_run_inputs_record_registry_json_and_its_sha256_in_state_json(self):
        with tempfile.TemporaryDirectory() as evidence:
            registry = {"a-mutant": "crates/rakka-actor/src/x/a.rs"}
            c.record_run_inputs(evidence, {"sha": "s"}, registry)
            raw = open(os.path.join(evidence, "registry.json"), "rb").read()
            state = c.load(os.path.join(evidence, "state.json"))
            self.assertEqual(json.loads(raw), registry)
            self.assertEqual(state["registry_sha256"], logic.sha256_file(os.path.join(evidence, "registry.json")))
            self.assertEqual(len(state["registry_sha256"]), 64)
            self.assertEqual(state["sha"], "s")


if __name__ == "__main__":
    unittest.main()
