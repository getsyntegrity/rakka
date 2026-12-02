"""Hardening of how result rows are read (F1-HARDENING items 3 and 4): an unreadable results.jsonl line is tolerated while resuming but a FINAL report that skipped any line
is never CERTIFIED; an infrastructure row first seen in the final read ends the campaign as ABORTED_INFRASTRUCTURE. Stub engine: no mutant, no cargo."""
import json, os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c
import certify_logic as logic
import test_certify_abort_policy as base


def write_rows(evidence, *lines):
    with open(os.path.join(evidence, "results.jsonl"), "w") as f:
        f.write("".join(lines))


def detected_line(name):
    return json.dumps({"name": name, "outcome": "DETECTED"}) + "\n"


class UnreadableResultRows(unittest.TestCase):
    TRUNCATED = '{"name": "c-mutant", "outcome": "DETEC'                # what a kill in the middle of a write leaves behind

    def killed_first_run(self, tmp):
        first = base.stage_run(tmp, "first", [], 143)
        write_rows(first, detected_line("a-mutant"), detected_line("b-mutant"), self.TRUNCATED)
        return first

    def test_resume_tolerates_the_truncated_line_and_counts_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            skipped = []
            rows = c.carried_rows(self.killed_first_run(tmp), skipped=skipped, root=tmp)
            self.assertEqual([r["name"] for r in rows], ["a-mutant", "b-mutant"])
            self.assertEqual(skipped, [self.TRUNCATED])

    def test_a_final_report_that_skipped_a_line_is_not_certified_even_when_the_mutant_was_rerun(self):
        with tempfile.TemporaryDirectory() as tmp:
            second = base.stage_run(tmp, "second", [base.step("c-mutant", "DETECTED")], 0, summary=base.SUMMARY_LINE, resumed_from=self.killed_first_run(tmp))
            result = base.drive(second)[3]
            data = json.load(open(os.path.join(second, "report.json")))
            self.assertEqual(result, "INCONSISTENT")
            self.assertEqual(data["inconsistent_reason"], "unreadable result rows: 1")
            self.assertIn("unreadable result rows: 1", open(os.path.join(second, "report.md")).read())

    def test_a_chain_without_unreadable_lines_still_certifies_and_has_no_reason(self):
        with tempfile.TemporaryDirectory() as tmp:
            first = base.stage_run(tmp, "first", [], 143)
            write_rows(first, detected_line("a-mutant"), detected_line("b-mutant"))
            second = base.stage_run(tmp, "second", [base.step("c-mutant", "DETECTED")], 0, summary=base.SUMMARY_LINE, resumed_from=first)
            self.assertEqual(base.drive(second)[3], "CERTIFIED")
            self.assertIsNone(json.load(open(os.path.join(second, "report.json")))["inconsistent_reason"])

    def test_the_verdict_function_rejects_any_unreadable_row_but_keeps_other_end_reasons(self):
        self.assertEqual(logic.final_verdict("CAMPAIGN", 0, base.CLEAN_SUMMARY, base.all_detected(), base.NAMES, True, unreadable_rows=1), "INCONSISTENT")
        self.assertEqual(logic.final_verdict("CAMPAIGN", 0, base.CLEAN_SUMMARY, base.all_detected(), base.NAMES, True, unreadable_rows=0), "CERTIFIED")
        self.assertEqual(logic.final_verdict("CAMPAIGN", 1, base.CLEAN_SUMMARY, base.all_detected(), base.NAMES, True, unreadable_rows=2), "FAIL")


class InfrastructureRowSeenInTheFinalRead(unittest.TestCase):
    def test_an_engine_that_ends_between_polls_with_an_infrastructure_row_is_aborted_infrastructure(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = base.stage_run(tmp, "r", [base.step("a-mutant", "BUILD_ERROR", base.BUILD_SIGNATURE)], 0)
            old, c.POLL_SECONDS = c.POLL_SECONDS, 0.6                 # the engine finishes during the first sleep: only the final read sees the row
            try:
                supervisor = c.Supervisor(evidence)
                code, aborted = supervisor.stage_d()
            finally:
                c.POLL_SECONDS = old
            self.assertTrue(aborted)
            self.assertIn("infrastructure failure proven by a-mutant", supervisor.state["abort_reason"])
            self.assertEqual(supervisor.report("ABORTED_INFRASTRUCTURE" if aborted else "CAMPAIGN", code, aborted), "ABORTED_INFRASTRUCTURE")


if __name__ == "__main__":
    unittest.main()
