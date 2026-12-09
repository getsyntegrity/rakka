#!/usr/bin/env python3
"""A `proposed` decision is never shown as an authorized or provisionally implemented divergence; a pending proposal, a documentary
reference to it and an answered decision stay legitimate; a baseline entry never hides another occurrence. Fixtures only: the real
corpus is exercised by one sandbox test at the end."""
import os, subprocess, sys, tempfile, unittest, shutil
from package_sandbox import PackageSandbox

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
from decision_consistency import AUDIT, BASELINE, clause_hash, problems

REGISTER_HEADER = "id\ttitle\tstatus\trecommendation\taffected_rows\tunits\tsource\tdecided_on\tdecided_by\tdecision\n"
INVENTORY_HEADER = "id\tunit\tfeature\tvisibility\tcontract\tevidence\ttests\tdepends_on\trust_equivalent\tscenarios\tanalysis\timpl\tvalidation\tnotes\n"
BASELINE_HEADER = "decision_id\tlocation\trule\tclause_hash\toccurrences\tfinding\tauthorization\treason\n"
AUDIT_HEADER = "decision_id\tverdict\tevidence\taudit\n"
CLAIM = "(a), implementada provisionalmente"


class DecisionConsistency(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="rakka-consistency-")
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)

    def put(self, relative, text):
        path = os.path.join(self.root, relative)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="") as target:
            target.write(text)

    def corpus(self, decisions, rows=(), code=None, baseline=()):
        """decisions: (id, status, recommendation); rows: (id, impl, notes); baseline: (id, location, rule, clause)."""
        self.put("docs/decisions/register.tsv", REGISTER_HEADER + "".join(
            f"{d[0]}\ttitle\t{d[1]}\t{d[2]}\t{d[3] if len(d) > 3 else 'rows'}\tU\tsrc\t\t\t\n" for d in decisions))
        self.put(AUDIT, AUDIT_HEADER + "".join(f"{i}\tUNAUTHORIZED-DIVERGENCE\tfile.rs:1\tAUDIT-A\n" for i in {b[0] for b in baseline}))
        self.put("docs/inventory/actor-classic.tsv", INVENTORY_HEADER + "".join(
            f"{i}\tU\tf\tpublic\tc\te\tt\t-\t-\ts\textracted\t{impl}\tvalidated\t{notes}\n" for i, impl, notes in rows))
        self.put("docs/inventory/actor-typed.tsv", INVENTORY_HEADER)
        for path, text in (code or {}).items():
            self.put(path, text)
        self.put(BASELINE, BASELINE_HEADER + "".join(
            f"{i}\t{where}\t{rule}\t{clause_hash(clause)}\t{(count or [1])[0]}\taudit-2026-12-02:{i}\tauthorized-2026-12-02\tunder audit\n" for i, where, rule, clause, *count in baseline))
        return problems(self.root)

    # (a) pending proposal: legitimate
    def test_a_pending_proposal_without_any_implementation_claim_passes(self):
        report = self.corpus([("Q-A-1", "proposed", "(a) recomendada; el Owner decide. Bloquea AC-A-001.")])
        self.assertEqual(([], [], []), (report.new, report.known, report.stale))

    # (b) documentary reference to a proposal: legitimate, also from a done row and from code
    def test_b_documentary_reference_from_done_row_and_code_passes(self):
        report = self.corpus([("Q-A-1", "proposed", "(a) recomendada")],
                             rows=[("AC-A-001", "done", "Sigue Pekko sin cambios. Ver Q-A-1 (propuesta, sin efecto).")],
                             code={"crates/x/src/a.rs": "// Q-A-1 is only proposed; behaviour follows Pekko.\n"})
        self.assertEqual([], report.new)

    # (c) answered decisions may carry any wording
    def test_c_answered_decision_may_say_implemented_provisionally_or_accepted(self):
        report = self.corpus([("Q-A-1", "accepted", "(a), implementada provisionalmente"),
                              ("Q-A-2", "accepted_with_changes", "(b), implementada provisionalmente"),
                              ("Q-A-3", "rejected", "implemented provisionally")],
                             rows=[("AC-A-001", "done", "Q-A-1 (aceptada), Q-A-2 implementada provisionalmente")])
        self.assertEqual([], report.new)

    # (d) a divergence implemented without authorization
    def test_d_proposed_decision_in_register_claimed_implemented_provisionally_fails(self):
        report = self.corpus([("Q-A-1", "proposed", "(a), implementada provisionalmente: el retardo negativo no se expresa")])
        self.assertEqual(["Q-A-1\tprovisional-claim"], [p.split(" | ")[0] for p in report.new])

    def test_d_english_wording_fails_too(self):
        report = self.corpus([("Q-A-1", "proposed", "(a), implemented provisionally")])
        self.assertEqual(1, len(report.new))

    def test_d_blocking_decision_is_also_unanswered(self):
        report = self.corpus([("Q-A-1", "blocking", "(a), implementada provisionalmente")])
        self.assertEqual(1, len(report.new))

    def test_clause_stating_the_code_follows_pekko_is_not_a_divergence_claim(self):
        report = self.corpus([("Q-A-1", "proposed", "(a), implementada provisionalmente: el codigo sigue a Pekko y nada difiere.")])
        self.assertEqual([], report.new)

    def test_row_note_claiming_a_proposed_decision_is_implemented_provisionally_fails(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")],
                             rows=[("AC-A-001", "partial", "Q-A-1 implementada provisionalmente en el cierre.")])
        self.assertEqual(["Q-A-1\tprovisional-claim"], [p.split(" | ")[0] for p in report.new])

    def test_proposed_id_directly_followed_by_accepted_wording_fails(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")],
                             rows=[("AC-A-001", "partial", "El Owner la dio por buena (Q-A-1 aceptada).")])
        self.assertEqual(["Q-A-1\taccepted-claim"], [p.split(" | ")[0] for p in report.new])

    def test_accepted_wording_next_to_another_answered_id_is_fine(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)"), ("Q-A-2", "accepted", "(a)")],
                             rows=[("AC-A-001", "partial", "Q-A-2 aceptada; Q-A-1 pendiente.")])
        self.assertEqual([], report.new)

    def test_code_comment_saying_proposed_decision_is_implemented_fails(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")],
                             code={"crates/x/tests/t.rs": "// Q-A-1 adoptada: implemented as the Owner chose\n"})
        self.assertEqual(["Q-A-1\taccepted-claim"], [p.split(" | ")[0] for p in report.new])

    # done row depending on an unanswered decision
    def test_done_row_with_open_question_marker_on_unanswered_decision_fails(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")], rows=[("AC-A-001", "done", "Contrato cubierto. Q: Q-A-1 (nombre del error).")])
        self.assertEqual(["Q-A-1\tdone-depends"], [p.split(" | ")[0] for p in report.new])

    def test_partial_row_may_carry_the_open_question_marker(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")], rows=[("AC-A-001", "partial", "Q: Q-A-1 (nombre del error).")])
        self.assertEqual([], report.new)

    def test_done_row_with_open_question_marker_on_answered_decision_passes(self):
        report = self.corpus([("Q-A-1", "accepted", "(a)")], rows=[("AC-A-001", "done", "Q: Q-A-1 (resuelta).")])
        self.assertEqual([], report.new)

    # decision ids in code must exist
    def test_decision_id_in_code_missing_from_register_fails(self):
        report = self.corpus([("Q-A-1", "accepted", "(a)")], code={"crates/x/src/a.rs": "// see Q-A-9\n"})
        self.assertEqual(["Q-A-9\tunknown-id-in-code"], [p.split(" | ")[0] for p in report.new])

    def test_decision_id_in_code_present_in_register_or_alias_passes(self):
        report = self.corpus([("Q-X-1", "accepted", "(a)")], code={"crates/x/src/a.rs": "// Q-X-1 and the alias Q-CFG-1\n"})
        self.assertEqual([], report.new)

    # A. wording is normalized: accents, case, spacing, line breaks, order and synonyms
    def violations(self, text, status="proposed"):
        return self.corpus([("Q-A-1", status, text)]).new

    def test_a_variants_of_the_provisional_implementation_claim_fail(self):
        for text in ("Provisionalmente   IMPLEMENTADA", "se implementa provisionalmente", "queda implementada de forma provisional",
                     "con carácter provisional, implementada", "Implementación provisional del retardo", "(a), implementada  provisionalmente"):
            with self.subTest(text=text): self.assertEqual(1, len(self.violations(text)))

    def test_a_claim_split_by_a_line_break_or_hyphenation_in_a_comment_fails(self):
        for text in ("implementada\nprovisionalmente", "implementada provi-\nsionalmente", "implementada\n// provisionalmente"):
            with self.subTest(text=text):
                report = self.corpus([("Q-A-1", "proposed", "(a)")], code={"crates/x/src/a.rs": f"// Q-A-1 {text}\n"})
                self.assertEqual(1, len(report.new))

    def test_a_decision_id_split_across_a_line_break_is_still_recognized(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")], code={"crates/x/src/a.rs": "// Q-A-\n// 1 implementada provisionalmente\n"})
        self.assertEqual(1, len(report.new))

    def test_a_non_claims_with_the_word_provisional_pass(self):
        for text in ("Texto provisional del contrato", "documentada provisionalmente, sin codigo", "decision provisional; implementada solo cuando el Owner responda"):
            with self.subTest(text=text): self.assertEqual([], self.violations(text))

    # B. the follows-Pekko exemption must be affirmative and about the same clause
    def test_b_negated_or_diverging_pekko_statement_does_not_exempt(self):
        for text in ("implementada provisionalmente: no sigue a Pekko", "implementada provisionalmente: difiere de Pekko en el texto",
                     "Implementada provisionalmente: NO sigue Pekko"):
            with self.subTest(text=text): self.assertEqual(1, len(self.violations(text)))

    def test_b_unrelated_follows_pekko_in_the_next_clause_does_not_exempt(self):
        self.assertEqual(1, len(self.violations("(a), implementada provisionalmente. Otra parte: nada difiere de Pekko.")))

    def test_b_affirmative_follows_pekko_in_the_same_clause_exempts(self):
        for text in ("implementada provisionalmente: sigue a Pekko", "implementada provisionalmente, nada difiere de Pekko", "implemented provisionally; follows Pekko"):
            with self.subTest(text=text): self.assertEqual([], self.violations(text.replace("; ", ", ") if ";" in text else text))

    # C. done rows and unanswered decisions
    def test_c_marker_is_tolerant_and_pending_wordings_count(self):
        for note in ("Q : Q-A-1 abierta", "q: q-a-1", "Falta: pendiente de Q-A-1", "Bloqueado por Q-A-1", "blocked by Q-A-1"):
            with self.subTest(note=note):
                self.assertEqual(["Q-A-1\tdone-depends"], [p.split(" | ")[0] for p in self.corpus([("Q-A-1", "proposed", "(a)")], rows=[("AC-A-001", "done", note)]).new])

    def test_c_done_row_listed_in_affected_rows_of_an_unanswered_decision_fails(self):
        decisions = [("Q-A-1", "proposed", "(a)", "AC-A-001 ; AC-A-002")]
        report = self.corpus(decisions, rows=[("AC-A-001", "done", "Contrato cubierto."), ("AC-A-002", "partial", "x"), ("AC-A-003", "done", "y")])
        self.assertEqual(["Q-A-1\tdone-affected"], [p.split(" | ")[0] for p in report.new])

    def test_c_parent_row_in_affected_rows_covers_its_done_children(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)", "AC-A-001")], rows=[("AC-A-001.1", "done", "ok")])
        self.assertEqual(1, len(report.new))

    def test_c_done_row_stating_it_keeps_pekko_semantics_for_that_decision_passes(self):
        decisions = [("Q-A-1", "proposed", "(a)", "AC-A-001"), ("Q-A-2", "proposed", "(a)", "AC-A-001")]
        passing = self.corpus(decisions[:1], rows=[("AC-A-001", "done", "Q-A-1 (propuesta): el codigo sigue a Pekko, sin cambios.")])
        self.assertEqual([], passing.new)
        other_id = self.corpus(decisions, rows=[("AC-A-001", "done", "Q-A-1 (propuesta): sigue a Pekko.")])
        self.assertEqual(["Q-A-2\tdone-affected"], [p.split(" | ")[0] for p in other_id.new])
        negated = self.corpus(decisions[:1], rows=[("AC-A-001", "done", "Q-A-1 (propuesta): no sigue a Pekko.")])
        self.assertEqual(1, len(negated.new))

    def test_c_documentary_references_from_done_rows_keep_passing(self):
        notes = ("Instanciar fuera de actorOf es AC-REF-006 (Q-A-1).", "Las diferencias de logging no se excluyen (Q-A-1, propuesta).",
                 "Q-A-1, citada en notas anteriores, solo atañe al log.", "Q-A-1 sigue propuesta.")
        for note in notes:
            with self.subTest(note=note):
                self.assertEqual([], self.corpus([("Q-A-1", "proposed", "(a)", "AC-OTHER")], rows=[("AC-A-001", "done", note)]).new)

    # baseline: a temporary exception for exactly one occurrence; it never hides anything else
    REGISTER_A1 = "docs/decisions/register.tsv#Q-A-1"

    def test_baseline_entry_makes_the_exact_violation_known_not_new(self):
        report = self.corpus([("Q-A-1", "proposed", CLAIM)], baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.assertEqual(([], 1, [], []), (report.new, len(report.known), report.stale, report.malformed))

    def test_same_id_different_location_is_new(self):
        report = self.corpus([("Q-A-1", "proposed", CLAIM)], rows=[("AC-A-001", "partial", "Q-A-1 implementada provisionalmente")],
                             baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.assertEqual(1, len(report.known))
        self.assertEqual(1, len(report.new))
        self.assertIn("actor-classic.tsv#AC-A-001.notes", report.new[0])

    def test_same_id_and_location_with_changed_wording_is_new_and_the_old_entry_stale(self):
        report = self.corpus([("Q-A-1", "proposed", "(a), implementada provisionalmente y ademas cambia el texto")],
                             baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.assertEqual((1, 1), (len(report.new), len(report.stale)))

    def test_second_occurrence_in_another_document_is_new(self):
        report = self.corpus([("Q-A-1", "proposed", CLAIM)], code={"crates/x/src/a.rs": "// Q-A-1 implementada provisionalmente\n"},
                             baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.assertEqual(1, len(report.known))
        self.assertTrue(report.new[0].startswith("Q-A-1\tprovisional-claim | crates/x/src/a.rs"))

    def test_second_clause_in_the_same_location_is_new(self):
        report = self.corpus([("Q-A-1", "proposed", CLAIM + ". Ademas implementada provisionalmente otra cosa.")],
                             baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM + ".")])
        self.assertEqual(1, len(report.new))

    TWICE = "Q-A-1 implementada provisionalmente. Q-A-1 implementada provisionalmente."
    NOTES_AT = "actor-classic.tsv#AC-A-001.notes"

    def test_verbatim_duplicate_of_a_baselined_clause_in_the_same_row_is_new(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")], rows=[("AC-A-001", "partial", self.TWICE)],
                             baseline=[("Q-A-1", self.NOTES_AT, "provisional-claim", "Q-A-1 implementada provisionalmente")])
        self.assertEqual((1, 1), (len(report.known), len(report.new)))
        self.assertIn("occurrence 2 of 2, baselined 1", report.new[0])

    def test_baseline_declaring_the_observed_occurrence_count_passes(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")], rows=[("AC-A-001", "partial", self.TWICE)],
                             baseline=[("Q-A-1", self.NOTES_AT, "provisional-claim", "Q-A-1 implementada provisionalmente", 2)])
        self.assertEqual(([], 2, []), (report.new, len(report.known), report.stale))

    def test_baseline_declaring_more_occurrences_than_exist_is_stale(self):
        report = self.corpus([("Q-A-1", "proposed", "(a)")], rows=[("AC-A-001", "partial", "Q-A-1 implementada provisionalmente")],
                             baseline=[("Q-A-1", self.NOTES_AT, "provisional-claim", "Q-A-1 implementada provisionalmente", 2)])
        self.assertEqual((0, 1), (len(report.new), len(report.stale)))

    def test_wildcard_entry_is_malformed_and_hides_nothing(self):
        self.corpus([("Q-A-1", "proposed", CLAIM)])
        self.put(BASELINE, BASELINE_HEADER + "*\t*\tprovisional-claim\t*\t1\taudit-2026-12-02:Q-A-1\tauthorized-2026-12-02\tunder audit\nQ-A-*\t*\t*\t*\t1\taudit-2026-12-02:Q-A-1\tauthorized-2026-12-02\tunder audit\n")
        report = problems(self.root)
        self.assertEqual(1, len(report.new))
        self.assertEqual(2, sum("wildcard" in m for m in report.malformed))

    def test_entry_for_a_violation_that_no_longer_exists_is_stale(self):
        report = self.corpus([("Q-A-1", "proposed", "(a) sin implementar")], baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.assertEqual(1, len(report.stale))

    def test_entry_for_the_wrong_rule_does_not_hide_the_violation(self):
        report = self.corpus([("Q-A-1", "proposed", CLAIM)], baseline=[("Q-A-1", self.REGISTER_A1, "done-depends", CLAIM)])
        self.assertEqual((1, 1), (len(report.new), len(report.stale)))

    def test_incomplete_and_duplicate_entries_are_malformed(self):
        self.corpus([("Q-A-1", "accepted", "(a)")])
        row = f"Q-A-1\t{self.REGISTER_A1}\tprovisional-claim\t{clause_hash(CLAIM)}\t1\tAUDIT\tunder audit\n"
        self.put(BASELINE, BASELINE_HEADER + f"Q-A-1\t{self.REGISTER_A1}\tprovisional-claim\t{clause_hash(CLAIM)}\t1\t\tunder audit\n" + row + row)
        report = problems(self.root)
        self.assertTrue(any("missing or empty" in m for m in report.malformed))
        self.assertTrue(any("duplicate" in m for m in report.malformed))

    # D. baseline findings must resolve in the audit file; unconfirmed entries are announced
    def test_d_finding_without_a_row_in_the_audit_file_fails(self):
        self.corpus([("Q-A-1", "proposed", CLAIM)], baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.put(AUDIT, AUDIT_HEADER)
        self.assertTrue(any("does not resolve" in m for m in problems(self.root).malformed))

    def test_d_unknown_authorization_value_is_malformed(self):
        self.corpus([("Q-A-1", "proposed", CLAIM)], baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.put(BASELINE, open(os.path.join(self.root, BASELINE)).read().replace("authorized-2026-12-02", "maybe"))
        self.assertTrue(any("authorization" in m for m in problems(self.root).malformed))

    def test_d_pending_confirmation_is_reported_as_temporary_debt(self):
        self.corpus([("Q-A-1", "proposed", CLAIM)], baseline=[("Q-A-1", self.REGISTER_A1, "provisional-claim", CLAIM)])
        self.put(BASELINE, open(os.path.join(self.root, BASELINE)).read().replace("authorized-2026-12-02", "temporary-debt-2026-12-02"))
        report = problems(self.root)
        self.assertEqual((0, 1), (len(report.new), len(report.debt)))


class DecisionConsistencyInPackageCheck(PackageSandbox):
    def run_check(self):
        return subprocess.run([sys.executable, "-I", os.path.join(self.root, "tools/package/check.py")], cwd=self.root,
                              capture_output=True, text=True, env=dict(os.environ, RAKKA_PACKAGE_ROOT=self.root)).stdout

    def test_package_check_reports_known_violations_and_fails_on_a_new_one(self):
        output = self.run_check()
        self.assertIn("decision_consistency known=11", output)
        self.assertIn("temporary exception, not an approved decision", output)
        self.assertNotIn("FAIL decision-consistency", output)
        register = self.read("docs/decisions/register.tsv").split("\n")
        for n, line in enumerate(register):
            fields = line.split("\t")
            if fields[0] == "Q-ASK-1": fields[3] += " (a), implementada provisionalmente"; register[n] = "\t".join(fields)
        self.write("docs/decisions/register.tsv", "\n".join(register))
        self.assertIn("FAIL decision-consistency: Q-ASK-1\tprovisional-claim", self.run_check())

    def test_document_stating_a_proposed_decision_implemented_provisionally_with_a_divergence_fails_without_baseline(self):
        os.remove(os.path.join(self.root, "docs/decisions/consistency-baseline.tsv"))
        self.assertIn("FAIL decision-consistency: Q-SUP-10\tprovisional-claim", self.run_check())


if __name__ == "__main__":
    unittest.main()
