#!/usr/bin/env python3
"""select_slices.py picks candidate slices by functional contract (row) from small synthetic repositories built in temporary directories."""
import json, os, shutil, subprocess, sys, tempfile, unittest

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "select_slices.py")
INVENTORY_HEADER = "id\tunit\tfeature\tvisibility\tcontract\tevidence\ttests\tdepends_on\trust_equivalent\tscenarios\tanalysis\timpl\tvalidation\tnotes"
REGISTER_HEADER = "id\ttitle\tstatus\trecommendation\taffected_rows\tunits\tsource\tdecided_on\tdecided_by\tdecision"
MAP_HEADER = "row_id\tunit\tmodule\tspec\tspec_seq\tanalysis\timpl\tvalidation_source\toracle\tdecisions\tcontract_doc"
EVIDENCE = "actor/src/main/scala/Thing.scala:10-20"


def plan_text(units):
    """units: {unit: (wave, [dependency units])}"""
    text = "# Plan\n"
    for wave in sorted({w for w, _ in units.values()}):
        text += f"## Ola {wave} - test\n\n| Unidad | Nombre | Filas | Depende de |\n|---|---|---|---|\n"
        for unit, (w, deps) in sorted(units.items()):
            if w == wave:
                text += f"| {unit} | NAME-{unit} | 1 | {', '.join(deps) or '-'} |\n"
    for unit, (w, deps) in sorted(units.items()):
        text += f"\n### {unit} NAME-{unit}\n- **Dependencias:** {', '.join(deps) or '-'}\n"
    return text


class Repo:
    def __init__(self, test, units=None):
        self.root = tempfile.mkdtemp(prefix="rakka-select-")
        test.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        self.units = units or {"P01": (0, [])}
        self.rows, self.decisions = [], {}
        os.makedirs(os.path.join(self.root, "docs/inventory/contracts"))
        os.makedirs(os.path.join(self.root, "docs/decisions"))
        self.put("docs/inventory/contracts/c.md", "x\n")

    def row(self, row_id, unit="P01", impl="pending", evidence=EVIDENCE, depends="-", decisions="", doc="c.md"):
        self.rows.append(dict(id=row_id, unit=unit, impl=impl, evidence=evidence, depends=depends, decisions=decisions, doc=doc))
        return self

    def decision(self, qid, status):
        self.decisions[qid] = status
        return self

    def put(self, path, text):
        with open(os.path.join(self.root, path), "w", encoding="utf-8") as target:
            target.write(text)

    def write(self):
        put = self.put
        put("docs/unit-plan.md", plan_text(self.units))
        for module, prefix in (("classic", "AC"), ("typed", "AT")):
            put(f"docs/inventory/actor-{module}.tsv", INVENTORY_HEADER + "\n" + "".join(
                f"{r['id']}\t{r['unit']}\tf\tpublic\tc\t{r['evidence']}\t-\t{r['depends']}\t-\t-\textracted\t{r['impl']}\tpartial\tn\n"
                for r in self.rows if r["id"].startswith(prefix)))
        put("docs/unit-rows.tsv", "row_id\tunit\n" + "".join(f"{r['id']}\t{r['unit']}\n" for r in self.rows))
        put("docs/contract-map.tsv", MAP_HEADER + "\n" + "".join(
            f"{r['id']}\t{r['unit']}\tclassic\ts\t1\textracted\t{r['impl']}\tv\to\t{r['decisions']}\tdocs/inventory/contracts/{r['doc']}\n" for r in self.rows))
        put("docs/decisions/register.tsv", REGISTER_HEADER + "\n" + "".join(
            f"{q}\tt\t{s}\trec\t-\t-\tsrc\t-\t-\t-\n" for q, s in sorted(self.decisions.items())))

    def run(self, *args, active=None):
        self.write()
        command = [sys.executable, "-I", TOOL, "--root", self.root, *args]
        if active is not None:
            path = os.path.join(self.root, "active.txt")
            self.put("active.txt", "\n".join(active) + "\n")
            command += ["--active", path]
        done = subprocess.run(command, capture_output=True, text=True)
        self.returncode, self.stderr = done.returncode, done.stderr
        return done.stdout

    def selected(self, *args, **kwargs):
        data = json.loads(self.run("--json", *args, **kwargs))
        return data, [[r["row"] for r in s["rows"]] for s in data["slices"]]


class SelectSlices(unittest.TestCase):
    def test_pending_row_with_evidence_is_selected(self):
        _, slices = Repo(self).row("AC-X-001").selected()
        self.assertEqual([["AC-X-001"]], slices)

    def test_same_inputs_give_identical_bytes_in_text_and_json(self):
        repo = Repo(self).row("AC-X-001").row("AC-X-002", impl="done").row("AC-X-003", evidence="-")
        for flags in ((), ("--json",)):
            self.assertEqual(repo.run(*flags), repo.run(*flags))

    def test_done_and_removed_rows_are_excluded(self):
        repo = Repo(self).row("AC-X-001", impl="done").row("AC-X-002", impl="removed_upstream").row("AC-X-003")
        data, slices = repo.selected()
        self.assertEqual([["AC-X-003"]], slices)
        self.assertEqual(["done"], data["excluded"]["rows"]["AC-X-001"])
        self.assertEqual(["removed_upstream"], data["excluded"]["rows"]["AC-X-002"])

    def test_decision_status_table(self):
        for status, selectable in (("proposed", False), ("blocking", False), ("accepted", True), ("accepted_with_changes", True), ("rejected", True), ("group", True)):
            with self.subTest(status=status):
                repo = Repo(self).decision("Q-X-1", status).row("AC-X-001", decisions="Q-X-1")
                data, slices = repo.selected()
                self.assertEqual([["AC-X-001"]] if selectable else [], slices)
                if not selectable:
                    self.assertEqual(["open_decision:Q-X-1"], data["excluded"]["rows"]["AC-X-001"])

    def test_decision_missing_from_register_counts_as_open(self):
        data, slices = Repo(self).row("AC-X-001", decisions="Q-X-9").selected()
        self.assertEqual([], slices)
        self.assertEqual(["open_decision:Q-X-9"], data["excluded"]["rows"]["AC-X-001"])

    def test_dependency_must_be_done(self):
        for dependency_impl, selectable in (("done", True), ("pending", False), ("partial", False), ("removed_upstream", False)):
            with self.subTest(dependency=dependency_impl):
                repo = Repo(self).row("AC-X-001", impl=dependency_impl).row("AC-X-002", depends="AC-X-001")
                data, slices = repo.selected()
                self.assertEqual(selectable, ["AC-X-002"] in slices)
                if not selectable:
                    self.assertEqual(["unsatisfied_dependency:AC-X-001"], data["excluded"]["rows"]["AC-X-002"])

    def test_dependency_outside_the_inventory_is_unsatisfied(self):
        data, _ = Repo(self).row("AC-X-001", depends="AC-Z-009").selected()
        self.assertEqual(["unsatisfied_dependency:AC-Z-009"], data["excluded"]["rows"]["AC-X-001"])

    def test_reference_to_decomposed_parent_means_all_children(self):
        repo = Repo(self).row("AC-X-001.1", impl="done").row("AC-X-001.2", impl="partial").row("AC-X-002", depends="AC-X-001")
        data, _ = repo.selected()
        self.assertEqual(["unsatisfied_dependency:AC-X-001.2"], data["excluded"]["rows"]["AC-X-002"])

    def test_missing_evidence_excludes(self):
        for evidence in ("-", "no citation here", "Thing.scala without line"):
            with self.subTest(evidence=evidence):
                data, _ = Repo(self).row("AC-X-001", evidence=evidence).selected()
                self.assertEqual(["missing_evidence"], data["excluded"]["rows"]["AC-X-001"])

    def test_missing_contract_document_excludes(self):
        data, _ = Repo(self).row("AC-X-001", doc="absent.md").selected()
        self.assertEqual(["missing_contract_doc"], data["excluded"]["rows"]["AC-X-001"])

    def test_active_slice_rows_are_excluded(self):
        repo = Repo(self).row("AC-X-001").row("AC-X-002")
        data, slices = repo.selected(active=["AC-X-001", ""])
        self.assertEqual([["AC-X-002"]], slices)
        self.assertEqual(["active_overlap"], data["excluded"]["rows"]["AC-X-001"])

    def test_active_row_unknown_to_the_inventory_is_an_error(self):
        repo = Repo(self).row("AC-X-001")
        repo.run(active=["AC-NOPE-1"])
        self.assertNotEqual(0, repo.returncode)

    def test_slices_follow_unit_plan_execution_order_not_alphabetical(self):
        repo = Repo(self, {"P01": (1, ["P09"]), "P09": (0, [])}).row("AC-X-001", unit="P01").row("AC-Y-001", unit="P09")
        data, _ = repo.selected("--unit-deps", "advisory")
        self.assertEqual(["P09", "P01"], [s["unit"] for s in data["slices"]])
        self.assertEqual([0, 1], [s["wave"] for s in data["slices"]])

    def test_strict_unit_dependency_requires_every_row_of_the_dependency_unit_closed(self):
        repo = Repo(self, {"P01": (0, []), "P02": (1, ["P01"])}).row("AC-A-001", unit="P01").row("AC-B-001", unit="P02")
        data, slices = repo.selected()
        self.assertEqual([["AC-A-001"]], slices)
        self.assertEqual(["unit_dependency_incomplete:P01"], data["excluded"]["rows"]["AC-B-001"])
        _, advisory = repo.selected("--unit-deps", "advisory")
        self.assertEqual([["AC-A-001"], ["AC-B-001"]], advisory)

    def test_text_output_reports_slices_counts_and_the_human_size_check(self):
        text = Repo(self).row("AC-X-001").row("AC-X-002", impl="done").run()
        self.assertIn("slice S001 unit=P01 wave=0", text)
        self.assertIn("AC-X-001", text)
        self.assertIn("done: 1", text)
        self.assertIn("400-line fit is a human check", text)

    def test_json_schema_is_stable(self):
        data, _ = Repo(self).row("AC-X-001").row("AC-X-002", impl="done").selected()
        self.assertEqual(["excluded", "max_rows", "schema", "size_check", "slices"], sorted(data))
        self.assertEqual(1, data["schema"])
        self.assertEqual(["counts", "rows"], sorted(data["excluded"]))
        self.assertEqual(["id", "module", "rows", "unit", "wave"], sorted(data["slices"][0]))
        self.assertEqual(["dependencies", "evidence", "row"], sorted(data["slices"][0]["rows"][0]))
        self.assertEqual({"done": 1}, data["excluded"]["counts"])

    def test_rows_are_grouped_by_unit_and_module_without_duplicates(self):
        repo = Repo(self, {"P01": (0, []), "P02": (0, [])}).row("AC-X-002").row("AC-X-001").row("AT-X-001").row("AC-Y-001", unit="P02")
        data, slices = repo.selected()
        self.assertEqual([["AC-X-001", "AC-X-002"], ["AT-X-001"], ["AC-Y-001"]], slices)
        self.assertEqual(["P01", "P01", "P02"], [s["unit"] for s in data["slices"]])

    def test_invalid_unit_deps_value_is_rejected(self):
        repo = Repo(self).row("AC-X-001")
        repo.run("--unit-deps", "lax")
        self.assertNotEqual(0, repo.returncode)

    def test_depends_on_tokens_that_are_not_row_ids_make_the_row_unselectable(self):
        for token in ("AC-CELL", "AC-DSP-*", "Q-X-5", "AC-UTIL (ByteString)", "AC-CFG-006 (getBytes)"):
            with self.subTest(token=token):
                data, slices = Repo(self).row("AC-X-001", depends=token).selected()
                self.assertEqual([], slices)
                self.assertEqual([f"unparsed_dependency:{token}"], data["excluded"]["rows"]["AC-X-001"])

    def test_every_unparsed_token_is_listed_next_to_a_valid_row_id(self):
        repo = Repo(self).row("AC-X-001", impl="done").row("AC-X-002", depends="AC-X-001, AC-CELL; AC-SYS")
        data, _ = repo.selected()
        self.assertEqual(["unparsed_dependency:AC-CELL", "unparsed_dependency:AC-SYS"], data["excluded"]["rows"]["AC-X-002"])

    def test_decision_alias_maps_to_the_register_id(self):
        repo = Repo(self).decision("Q-X-1", "accepted").row("AC-X-001", decisions="Q-CFG-1")
        self.assertEqual([["AC-X-001"]], repo.selected()[1])

    def test_cycle_is_selected_only_as_one_slice_when_every_member_is_selectable(self):
        repo = Repo(self).row("AC-X-001", depends="AC-X-002").row("AC-X-002", depends="AC-X-001")
        data, slices = repo.selected()
        self.assertEqual([["AC-X-001", "AC-X-002"]], slices)
        self.assertIn("cycle", json.dumps(data["slices"][0]["rows"][0]["dependencies"]))

    def test_cycle_with_an_unselectable_member_excludes_all_members(self):
        repo = Repo(self).decision("Q-X-1", "proposed").row("AC-X-001", depends="AC-X-002").row("AC-X-002", depends="AC-X-001", decisions="Q-X-1")
        data, slices = repo.selected()
        self.assertEqual([], slices)
        self.assertEqual(["cycle_member_excluded:AC-X-002"], data["excluded"]["rows"]["AC-X-001"])

    def test_cycle_larger_than_max_rows_is_excluded(self):
        repo = Repo(self).row("AC-X-001", depends="AC-X-002").row("AC-X-002", depends="AC-X-001")
        data, slices = repo.selected("--max-rows", "1")
        self.assertEqual([], slices)
        self.assertEqual(["cycle_too_large"], data["excluded"]["rows"]["AC-X-001"])

    def test_cycle_member_with_unsatisfied_outside_dependency_excludes_the_cycle(self):
        repo = Repo(self).row("AC-X-000", impl="partial", evidence="-").row("AC-X-001", depends="AC-X-002").row("AC-X-002", depends="AC-X-001, AC-X-000")
        data, slices = repo.selected()
        self.assertEqual([], slices)
        self.assertEqual(["unsatisfied_dependency:AC-X-000"], data["excluded"]["rows"]["AC-X-002"])
        self.assertEqual(["cycle_member_excluded:AC-X-002"], data["excluded"]["rows"]["AC-X-001"])

    def test_max_rows_groups_by_unit_and_never_mixes_units(self):
        repo = Repo(self, {"P01": (0, []), "P02": (0, [])})
        for n in range(1, 6):
            repo.row(f"AC-X-00{n}")
        repo.row("AC-Y-001", unit="P02")
        data, slices = repo.selected("--max-rows", "2")
        self.assertEqual([["AC-X-001", "AC-X-002"], ["AC-X-003", "AC-X-004"], ["AC-X-005"], ["AC-Y-001"]], slices)
        self.assertEqual(["P01", "P01", "P01", "P02"], [s["unit"] for s in data["slices"]])

    def test_default_max_rows_is_three(self):
        repo = Repo(self)
        for n in range(1, 6):
            repo.row(f"AC-X-00{n}")
        self.assertEqual([3, 2], [len(s) for s in repo.selected()[1]])

    def test_no_duplicate_rows_across_slices(self):
        repo = Repo(self).row("AC-X-001", depends="AC-X-002").row("AC-X-002", depends="AC-X-001")
        for n in range(3, 9):
            repo.row(f"AC-X-00{n}")
        _, slices = repo.selected("--max-rows", "2")
        flat = [r for s in slices for r in s]
        self.assertEqual(len(flat), len(set(flat)))
        self.assertEqual(8, len(flat))

    def test_explain_lists_every_failing_reason_and_selected_rows_say_so(self):
        repo = Repo(self).decision("Q-X-1", "proposed").row("AC-X-001", evidence="-", decisions="Q-X-1").row("AC-X-002")
        text = repo.run("--explain", "AC-X-001")
        self.assertIn("AC-X-001: excluded", text)
        self.assertIn("open_decision:Q-X-1", text)
        self.assertIn("missing_evidence", text)
        self.assertIn("AC-X-002: selectable", repo.run("--explain", "AC-X-002"))
        repo.run("--explain", "AC-NOPE-1")
        self.assertNotEqual(0, repo.returncode)

    def test_self_reference_alone_is_unsatisfied(self):
        data, slices = Repo(self).row("AC-X-001", depends="AC-X-001").selected()
        self.assertEqual([], slices)
        self.assertEqual(["unsatisfied_dependency:AC-X-001"], data["excluded"]["rows"]["AC-X-001"])

    def test_empty_tokens_repeated_separators_and_spaces_are_ignored(self):
        repo = Repo(self).row("AC-X-001", impl="done").row("AC-X-002", impl="done").row("AC-X-003", depends=" AC-X-001 ,, ;AC-X-002 ; ")
        self.assertEqual([["AC-X-003"]], repo.selected()[1])

    def test_lowercase_row_id_is_an_unparsed_token(self):
        data, _ = Repo(self).row("AC-X-001", impl="done").row("AC-X-002", depends="ac-x-001").selected()
        self.assertEqual(["unparsed_dependency:ac-x-001"], data["excluded"]["rows"]["AC-X-002"])

    def test_decomposed_parent_reference_is_satisfied_when_all_children_are_done(self):
        repo = Repo(self).row("AC-X-001.1", impl="done").row("AC-X-001.2", impl="done").row("AC-X-002", depends="AC-X-001")
        self.assertEqual([["AC-X-002"]], repo.selected()[1])

    def test_dependency_state_is_reported_per_row(self):
        repo = Repo(self).row("AC-X-001", impl="done").row("AC-X-002", depends="AC-X-001")
        data, _ = repo.selected()
        self.assertEqual([{"row": "AC-X-001", "state": "done"}], data["slices"][0]["rows"][0]["dependencies"])


if __name__ == "__main__":
    unittest.main()
