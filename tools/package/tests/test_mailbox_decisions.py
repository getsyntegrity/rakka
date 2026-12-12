#!/usr/bin/env python3
"""ADR-0001 mailbox decisions as the Owner answered them on 2026-11-20: Q-MBX-5, 6, 8, 9 and 10 are accepted.

Q-MBX-2 and 3 stay proposed. Q-MBX-1 is proposed, or decided with a matching row in owner-decisions.tsv.
Reads the generated register and the Owner file of the working tree.
"""
import csv, os, unittest

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
ACCEPTED = ("Q-MBX-5", "Q-MBX-6", "Q-MBX-8", "Q-MBX-9", "Q-MBX-10")
STILL_PROPOSED = ("Q-MBX-2", "Q-MBX-3")
DECIDED = ("accepted", "accepted_with_changes", "rejected")


def table(name):
    with open(os.path.join(REPO, "docs/decisions", name), encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE))


def register():
    return {r["id"]: r for r in table("register.tsv")}


class MailboxDecisions(unittest.TestCase):
    def test_owner_answers_are_registered_with_date_and_author(self):
        reg = register()
        for qid in ACCEPTED:
            self.assertEqual("accepted", reg[qid]["status"], qid)
            self.assertEqual("2026-11-20", reg[qid]["decided_on"], qid)
            self.assertTrue(reg[qid]["decided_by"].startswith("Owner"), qid)
            self.assertTrue(reg[qid]["decision"], qid)

    def test_the_other_mailbox_decisions_are_not_approved(self):
        reg = register()
        for qid in STILL_PROPOSED:
            self.assertEqual("proposed", reg[qid]["status"], qid)
            self.assertFalse(reg[qid].get("decided_on"), qid)

    def assert_proposed_or_decided_by_the_owner(self, register_rows, owner_rows):
        rows = [r for r in register_rows if r["id"] == "Q-MBX-1"]
        self.assertEqual(1, len(rows), "register rows")
        row = rows[0]
        answers = [r for r in owner_rows if r["id"] == "Q-MBX-1"]
        if row["status"] == "proposed":
            self.assertFalse(row.get("decided_on"), "proposed with a date")
            self.assertEqual([], answers, "proposed with an owner row")
            return
        self.assertIn(row["status"], DECIDED, "unknown status")
        self.assertEqual(1, len(answers), "owner rows")
        for column in ("status", "decided_on", "decided_by", "decision"):
            self.assertTrue(answers[0][column], "empty " + column)
            self.assertEqual(answers[0][column], row.get(column), "mismatched " + column)
        self.assertTrue(answers[0]["decided_by"].startswith("Owner"), "author is not the Owner")

    def test_mbx_1_is_proposed_or_decided_by_the_owner(self):
        self.assert_proposed_or_decided_by_the_owner(table("register.tsv"), table("owner-decisions.tsv"))

    def test_a_proposed_or_backed_mbx_1_is_admitted(self):
        proposed = {"id": "Q-MBX-1", "status": "proposed", "decided_on": "", "decided_by": "", "decision": ""}
        with self.subTest("proposed"):
            self.assert_proposed_or_decided_by_the_owner([proposed], [])
        for status in ("accepted", "accepted_with_changes", "rejected"):
            answer = dict(proposed, status=status, decided_on="2000-01-01", decided_by="Owner", decision="(a)")
            with self.subTest(status):
                self.assert_proposed_or_decided_by_the_owner([answer], [answer])

    def test_an_unbacked_or_inconsistent_mbx_1_is_refused(self):
        answer = {"id": "Q-MBX-1", "status": "accepted_with_changes", "decided_on": "2000-01-01",
                  "decided_by": "Owner", "decision": "(a)"}
        proposed = dict(answer, status="proposed", decided_on="", decided_by="", decision="")
        agent = dict(answer, decided_by="agent")
        silent = dict(answer, decision="")
        cases = (
            ("proposed with a date", [dict(proposed, decided_on="2000-01-01")], []),
            ("proposed with an owner row", [proposed], [answer]),
            ("unknown status", [dict(answer, status="blocking")], [dict(answer, status="blocking")]),
            ("empty decision", [silent], [silent]),
            ("mismatched status", [dict(answer, status="rejected")], [answer]),
            ("mismatched decided_on", [dict(answer, decided_on="2000-01-02")], [answer]),
            ("mismatched decided_by", [dict(answer, decided_by="Owner (other)")], [answer]),
            ("mismatched decision", [dict(answer, decision="(c)")], [answer]),
            ("author is not the Owner", [agent], [agent]),
            ("owner rows", [answer], []),
            ("owner rows", [answer], [answer, answer]),
            ("register rows", [answer, answer], [answer]),
        )
        for reason, register_rows, owner_rows in cases:
            with self.subTest(reason, owners=len(owner_rows)), self.assertRaisesRegex(AssertionError, reason):
                self.assert_proposed_or_decided_by_the_owner(register_rows, owner_rows)


if __name__ == "__main__":
    unittest.main()
