"""Hardening of the certification final verdict (F1-HARDENING items 1 and 2, plus the cancelled and total gaps): the verdict can only get stricter, never looser.
Stub engine: no mutant, no cargo."""
import json, os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c
import test_certify_abort_policy as base

ZERO_SUMMARY = {"detected": 0, "total": 0, "undetected": 0, "errors": 0, "pending": 0, "control": "CLEAN"}


def record_detected(evidence, *names):
    with open(os.path.join(evidence, "results.jsonl"), "w") as f:
        f.writelines(json.dumps({"name": name, "outcome": "DETECTED"}) + "\n" for name in names)


def point_resumed_from(evidence, target):
    state = c.load(os.path.join(evidence, "state.json"))
    state["resumed_from"] = target
    c.save(os.path.join(evidence, "state.json"), state)


def run_dir(tmp, label, resumed_from, steps):
    return base.stage_run(tmp, label, steps, 0, summary=base.SUMMARY_LINE, resumed_from=resumed_from)


class EmptyCatalog(unittest.TestCase):
    def test_an_empty_catalog_with_no_rows_and_a_zero_summary_is_never_certified(self):
        self.assertEqual(base.verdict([], summary=ZERO_SUMMARY, registered=set()), "INCONSISTENT")


class ResumedChain(unittest.TestCase):
    def cyclic_pair(self, tmp):
        first, second = run_dir(tmp, "first", None, []), None
        second = run_dir(tmp, "second", first, [])
        record_detected(first, "a-mutant")
        record_detected(second, "b-mutant")
        point_resumed_from(first, second)                           # first and second now point at each other
        return first, second

    def test_a_cycle_in_the_resumed_from_chain_terminates_and_is_reported_as_broken(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, second = self.cyclic_pair(tmp)
            problems = []
            rows = c.carried_rows(second, problems=problems, root=tmp)
            self.assertEqual(sorted(r["name"] for r in rows), ["a-mutant", "b-mutant"])
            self.assertTrue(any("cycle" in p for p in problems), problems)

    def test_a_cyclic_chain_that_carries_every_mutant_cannot_certify(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, second = self.cyclic_pair(tmp)
            third = run_dir(tmp, "third", second, [base.step("c-mutant", "DETECTED")])
            self.assertEqual(base.drive(third)[3], "INCONSISTENT")
            self.assertTrue(any("cycle" in p for p in json.load(open(os.path.join(third, "report.json")))["chain_problems"]))

    def test_a_missing_state_json_in_the_chain_is_reported_and_cannot_certify(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = run_dir(tmp, "first", None, [])
            record_detected(first, "a-mutant", "b-mutant")
            second = run_dir(tmp, "second", first, [base.step("c-mutant", "DETECTED")])
            os.remove(os.path.join(first, "state.json"))
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")
            self.assertTrue(any("state.json" in p for p in json.load(open(os.path.join(second, "report.json")))["chain_problems"]))

    def test_a_missing_results_jsonl_in_the_chain_loses_its_mutants_and_cannot_certify(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = run_dir(tmp, "first", None, [])
            second = run_dir(tmp, "second", first, [base.step("c-mutant", "DETECTED")])
            self.assertFalse(os.path.exists(os.path.join(first, "results.jsonl")))
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")

    def test_a_carried_detected_superseded_by_an_error_in_the_rerun_is_not_certified(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = run_dir(tmp, "first", None, [base.step("a-mutant", "DETECTED"), base.step("b-mutant", "DETECTED")])
            base.drive(first)
            second = run_dir(tmp, "second", first, [base.step("a-mutant", "TIMEOUT", "cargo test"), base.step("c-mutant", "DETECTED")])
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")


class CancelledAndTotals(unittest.TestCase):
    def test_an_engine_that_exits_zero_after_the_supervisor_was_cancelled_is_not_certified(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = run_dir(tmp, "r", None, [base.step(n, "DETECTED") for n in ("a-mutant", "b-mutant", "c-mutant")])
            supervisor = c.Supervisor(evidence)
            old, c.POLL_SECONDS = c.POLL_SECONDS, 0.02
            try:
                code, aborted = supervisor.stage_d()
            finally:
                c.POLL_SECONDS = old
            supervisor.cancelled = True                              # SIGTERM arrived while the engine was finishing
            self.assertEqual(supervisor.report("CAMPAIGN", code, aborted), "CANCELLED")

    def test_an_engine_total_different_from_the_catalog_size_is_inconsistent_even_with_equal_names(self):
        for total in (2, 4):
            summary = {**base.CLEAN_SUMMARY, "total": total, "detected": total}
            with self.subTest(total=total):
                self.assertEqual(base.verdict(base.all_detected(), summary=summary), "INCONSISTENT")


if __name__ == "__main__":
    unittest.main()
