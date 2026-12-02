"""Focused tests of the supervisor's deterministic logic (no mutant, no cargo, no rust-anything)."""
import os, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify_logic as c

SIGNATURE = "error: couldn't read `/var/T/pekko-mutants-1-x/mailbox-queue-is-lifo/rakka-actor/../../cases/oracle-ids/event-bus.txt`: No such file or directory (os error 2)"


class PureLogic(unittest.TestCase):
    def test_a_missing_scratch_file_is_proven_infrastructure_and_an_ordinary_compile_error_is_the_mutants(self):
        self.assertTrue(c.is_infrastructure("BUILD_ERROR", SIGNATURE))
        self.assertFalse(c.is_infrastructure("BUILD_ERROR", "error[E0425]: cannot find value `x` in this scope"))
        self.assertTrue(c.is_infrastructure("HARNESS_ERROR", "anything"))
        for outcome in ("DETECTED", "UNDETECTED", "TIMEOUT", "PATCH_ERROR"):
            self.assertFalse(c.is_infrastructure(outcome, SIGNATURE))

    def test_families(self):
        self.assertEqual(c.family_of("crates/rakka-actor/src/dispatch/mailbox.rs"), "dispatch")
        self.assertEqual(c.family_of("crates/rakka-actor/src/lib.rs"), "src-root")
        self.assertEqual(c.family_of("tools/parity/na_q_cfg_30.py"), "tools")

    def test_tally_keeps_timeouts_and_build_errors_apart_from_detected(self):
        counts = c.tally([{"outcome": o} for o in ("DETECTED", "TIMEOUT", "BUILD_ERROR", "BUDGET_EXHAUSTED")])
        self.assertEqual((counts["DETECTED"], counts["TIMEOUT"], counts["BUILD_ERROR"], counts["OTHER"]), (1, 1, 1, 1))

    def test_summary_line_of_the_engine_is_parsed(self):
        s = c.engine_summary("x\nMUTANTS fresh-detected 600/609  undetected 1  errors 2  pending 6  control CLEAN\n")
        self.assertEqual((s["detected"], s["total"], s["undetected"], s["errors"], s["pending"], s["control"]), (600, 609, 1, 2, 6, "CLEAN"))
        self.assertIsNone(c.engine_summary("no summary"))

    def test_pass_needs_everything_detected_a_clean_control_and_an_engine_pass(self):
        ok = {"detected": 609, "total": 609, "undetected": 0, "errors": 0, "pending": 0, "control": "CLEAN"}
        counts = {"DETECTED": 609}
        self.assertEqual(c.final_verdict("CAMPAIGN", 0, ok, counts, 609), "PASS")
        self.assertEqual(c.final_verdict("CAMPAIGN", 0, {**ok, "control": "FAILED"}, counts, 609), "INCONSISTENT")
        self.assertEqual(c.final_verdict("CAMPAIGN", 0, {**ok, "detected": 600}, counts, 609), "INCONSISTENT")
        self.assertEqual(c.final_verdict("CAMPAIGN", 0, None, counts, 609), "INCONSISTENT")
        self.assertEqual(c.final_verdict("CAMPAIGN", 3, ok, counts, 609), "INCOMPLETE")
        self.assertEqual(c.final_verdict("CAMPAIGN", 143, ok, counts, 609), "CANCELLED")
        self.assertEqual(c.final_verdict("CAMPAIGN", 1, ok, counts, 609), "FAIL")
        self.assertEqual(c.final_verdict("SMOKE_FAILED", None, None, counts, 609), "SMOKE_FAILED")
        self.assertEqual(c.final_verdict("ABORTED_INFRASTRUCTURE", 143, ok, counts, 609), "ABORTED_INFRASTRUCTURE")

    def test_resume_needs_the_same_sha_engine_and_worktree(self):
        prev = {"sha": "a", "engine_id": "e", "worktree": "/w"}
        self.assertTrue(c.resume_compatible(prev, "a", "e", "/w"))
        for args in (("b", "e", "/w"), ("a", "f", "/w"), ("a", "e", "/x")):
            self.assertFalse(c.resume_compatible(prev, *args))
        self.assertFalse(c.resume_compatible(None, "a", "e", "/w"))

    def test_pace_needs_a_sample_and_durations_group_by_family(self):
        self.assertIsNone(c.pace([1.0, 2.0]))
        self.assertEqual(c.pace([0, 10, 20, 30]), 10)
        rows = [{"family": "a", "time": 100.0, "since_start": 100}, {"family": "a", "time": 130.0}, {"family": "b", "time": 140.0}]
        d = c.durations(rows)
        self.assertEqual((d["a"]["mutants"], d["a"]["seconds"], d["b"]["seconds"]), (2, 130, 10))


if __name__ == "__main__":
    unittest.main()
