"""Robustness of the reading of results.jsonl and of the resumed chain identity (review residuals of H2): a line that is not valid UTF-8, a blank line, a JSON null or any row that is
not an object with a name and an outcome is a counted unreadable row (tolerated on resume, never CERTIFIED in the final report), never a traceback; the worktree is compared by
realpath; a link without engine_id, or reached through a symlink out of the evidence root, is a chain problem. Forged files; stub engine: no mutant, no cargo."""
import json, os, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import certify as c
import test_certify_abort_policy as base

GOOD = [json.dumps({"name": n, "outcome": "DETECTED"}) + "\n" for n in ("a-mutant", "b-mutant")]
BAD_LINES = {"not valid utf-8": b'{"name": "c-\xff\xfe", "outcome": "DETECTED"}\n', "a blank line": b"\n", "a json null": b"null\n", "a json list": b"[1, 2]\n",
             "an object without a name": b'{"outcome": "DETECTED"}\n', "a name that is not text": b'{"name": 7, "outcome": "DETECTED"}\n'}


def write_raw(evidence, *chunks):
    with open(os.path.join(evidence, "results.jsonl"), "wb") as f:
        f.write(b"".join(chunk.encode() if isinstance(chunk, str) else chunk for chunk in chunks))


def forge(evidence, **changes):
    state = c.load(os.path.join(evidence, "state.json"))
    state.update(changes)
    c.save(os.path.join(evidence, "state.json"), state)


def resumed_pair(tmp, bad_line):
    first = base.stage_run(tmp, "first", [], 143)
    write_raw(first, *GOOD, bad_line)
    return first, base.stage_run(tmp, "second", [base.step("c-mutant", "DETECTED")], 0, summary=base.SUMMARY_LINE, resumed_from=first)


class UnreadableRowKinds(unittest.TestCase):
    def test_every_kind_of_bad_line_is_counted_not_raised_and_the_good_rows_survive(self):
        for label, bad in BAD_LINES.items():
            with self.subTest(label), tempfile.TemporaryDirectory() as tmp:
                first, _ = resumed_pair(tmp, bad)
                skipped = []
                rows = c.carried_rows(first, skipped=skipped, root=tmp)
                self.assertEqual([r["name"] for r in rows], ["a-mutant", "b-mutant"])
                self.assertEqual(len(skipped), 1)

    def test_the_supervisor_starts_and_the_final_report_is_inconsistent_with_the_reason(self):
        for label, bad in BAD_LINES.items():
            with self.subTest(label), tempfile.TemporaryDirectory() as tmp:
                _, second = resumed_pair(tmp, bad)
                self.assertEqual(base.drive(second)[3], "INCONSISTENT")
                self.assertEqual(json.load(open(os.path.join(second, "report.json")))["inconsistent_reason"], "unreadable result rows: 1")

    def test_a_bad_line_in_a_link_below_the_immediate_parent_is_counted_too(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, second = resumed_pair(tmp, BAD_LINES["not valid utf-8"])
            third = base.stage_run(tmp, "third", [base.step("c-mutant", "DETECTED")], 0, summary=base.SUMMARY_LINE, resumed_from=second)
            self.assertEqual(base.drive(third)[3], "INCONSISTENT")
            self.assertEqual(json.load(open(os.path.join(third, "report.json")))["inconsistent_reason"], "unreadable result rows: 1")

    def test_status_does_not_crash_on_a_bad_line(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, _ = resumed_pair(tmp, BAD_LINES["a json null"])
            write_raw(first, *GOOD, BAD_LINES["not valid utf-8"], BAD_LINES["a json null"])
            c.save(os.path.join(first, "state.json"), {**c.load(os.path.join(first, "state.json")), "status": "FINISHED", "stage": "E"})
            self.assertEqual(c.cmd_status(["--run", first]), 0)


class ChainIdentityRobustness(unittest.TestCase):
    def test_a_link_without_an_engine_id_is_a_chain_problem(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, second = resumed_pair(tmp, b"")
            state = c.load(os.path.join(first, "state.json"))
            del state["engine_id"]
            c.save(os.path.join(first, "state.json"), state)
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")
            self.assertTrue(any("engine_id" in p for p in json.load(open(os.path.join(second, "report.json")))["chain_problems"]))

    def test_a_symlinked_worktree_path_is_the_same_worktree(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, second = resumed_pair(tmp, b"")
            worktree = c.load(os.path.join(second, "state.json"))["worktree"]
            alias = os.path.join(tmp, "alias-of-the-worktree")
            os.symlink(worktree, alias)
            forge(first, worktree=alias)
            self.assertEqual(base.drive(second)[3], "CERTIFIED")

    def test_a_different_worktree_is_still_a_chain_problem(self):
        with tempfile.TemporaryDirectory() as tmp:
            first, second = resumed_pair(tmp, b"")
            forge(first, worktree=os.path.join(tmp, "another"))
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")

    def test_a_symlink_inside_the_root_that_leads_out_of_it_is_outside(self):
        with tempfile.TemporaryDirectory() as tmp, tempfile.TemporaryDirectory() as elsewhere:
            first, second = resumed_pair(tmp, b"")
            outside = os.path.join(elsewhere, "ev")
            os.rename(first, outside)
            link = os.path.join(tmp, "looks-inside")
            os.symlink(outside, link)
            forge(second, resumed_from=link)
            problems = []
            self.assertEqual(c.carried_rows(link, problems=problems, root=tmp), [])
            self.assertTrue(any("evidence root" in p for p in problems), problems)
            self.assertEqual(base.drive(second)[3], "INCONSISTENT")


if __name__ == "__main__":
    unittest.main()
