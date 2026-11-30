#!/usr/bin/env python3
"""A row verified as removed in Apache Pekko 2.0.0 (`impl=removed_upstream`) stays in the denominator, is neither done nor
pending work, and is reported apart. Expectations are literal. Runs in a temporary copy."""
import os, re, shutil, subprocess, sys, tempfile, unittest
from package_sandbox import OWNER_FILE, REPO, PackageSandbox

sys.path.insert(0, os.path.join(REPO, "tools/package"))
from closures import removal_evidence_problem

INVENTORY = "docs/inventory/actor-classic.tsv"
REMOVED_ROWS = ("AC-SYS-021", "AC-EVT-021", "AC-JAPI-005.4", "AC-JAPI-009.1", "AC-JAPI-009.2", "AC-JAPI-009.3")
LISTED = "AC-SYS-021, AC-EVT-021, AC-JAPI-005.4, AC-JAPI-009.1, AC-JAPI-009.2, AC-JAPI-009.3"
STILL_PENDING = ("AC-ASK-016", "AC-UTIL-018.4", "AC-JAPI-004.3")
FILTERS = "actor/src/main/mima-filters/2.0.x.backwards.excludes/remove-deprecated-methods.excludes"
MARKER = ("RETIRADA EN UPSTREAM 2.0.0 (verificada contra upstream; instrucción del Owner 2026-11-29): evidencia "
          + FILTERS + ":19")


class RemovedUpstream(PackageSandbox):
    def setUp(self):
        super().setUp()
        shutil.copy(os.path.join(REPO, OWNER_FILE), os.path.join(self.root, OWNER_FILE))  # closures need the real answers

    def fields(self, relative, row_id):
        return next(line.split("\t") for line in self.read(relative).splitlines() if line.split("\t")[0] == row_id)

    def set_row(self, row_id, impl=None, validation=None, notes=None):
        lines = self.read(INVENTORY).split("\n")
        for n, line in enumerate(lines):
            row = line.split("\t")
            if row[0] != row_id: continue
            for column, value in ((11, impl), (12, validation), (13, notes)):
                if value is not None: row[column] = value
            lines[n] = "\t".join(row)
        self.write(INVENTORY, "\n".join(lines))

    def check_output(self):
        return subprocess.run([sys.executable, "-I", os.path.join(self.root, "tools/package/check.py")], cwd=self.root,
                              capture_output=True, text=True, env=dict(os.environ, RAKKA_PACKAGE_ROOT=self.root)).stdout

    def progress_section(self, title):
        return self.read("docs/progress.md").split(f"## {title}\n", 1)[1].split("\n## ", 1)[0]

    def test_the_six_verified_rows_are_removed_upstream_and_the_replaced_ones_stay_pending(self):
        for row_id in REMOVED_ROWS:
            self.assertEqual(["removed_upstream", "documented"], self.fields(INVENTORY, row_id)[11:13], row_id)
        for row_id in STILL_PENDING:
            self.assertEqual("pending", self.fields(INVENTORY, row_id)[11], row_id)

    def test_removed_rows_are_not_assigned_to_an_implementation_spec(self):
        self.regenerate()
        for row_id in REMOVED_ROWS:
            mapped = self.fields("docs/contract-map.tsv", row_id)
            self.assertEqual(("(retirada en upstream)", "removed_upstream", "ninguno: retirada en upstream"),
                             (mapped[3], mapped[6], mapped[8]), row_id)
        folder = os.path.join(self.root, "docs/superpowers/plans/units")
        specs = "".join(self.read("docs/superpowers/plans/units/" + name) for name in sorted(os.listdir(folder)))
        tasks = "\n".join(line for line in specs.splitlines() if line.startswith(("Filas:", "| AC-")))
        for row_id in REMOVED_ROWS:
            self.assertIsNone(re.search(re.escape(row_id) + r"(?![\d.])", tasks), row_id)

    def test_progress_keeps_removed_rows_in_the_denominator_and_out_of_done(self):
        self.regenerate()
        classic = [cell.strip() for cell in self.progress_section("Resumen").split("| Classic (`rakka-actor`) |")[1].split("\n")[0].split("|")]
        in_scope, done, partial, pending, removed = (int(cell) for cell in classic[:5])
        self.assertEqual((520, 6), (in_scope, removed))
        self.assertEqual(in_scope, done + partial + pending + removed)

    def test_progress_lists_removed_rows_in_their_own_section(self):
        self.regenerate()
        section = self.progress_section("Filas retiradas en upstream (no cuentan como done)")
        self.assertIn("6 fila(s)", section)
        self.assertIn(LISTED, section)

    def test_progress_separates_migrated_removed_and_not_applicable_rows(self):
        self.regenerate()
        section = self.progress_section("Migradas, retiradas y no aplicables")
        rows = {line.split("|")[1].strip(): [cell.strip() for cell in line.split("|")[2:-1]]
                for line in section.splitlines() if line.startswith("| ")}
        self.assertEqual(["Classic", "Typed", "Total"], rows["Categoría"])
        self.assertEqual(["6", "0", "6"], rows["Retiradas en upstream (no cuentan como done)"])
        self.assertEqual(["4", "0", "4"], rows["Done sin implementación propia: eliminado en 2.0.0"])
        self.assertEqual(["3", "0", "3"], rows["Done sin implementación propia: equivalencia documentada"])
        self.assertEqual(["5", "0", "5"], rows["Excluidas por el Owner (no aplicables)"])
        total = [sum(int(cells[column]) for name, cells in rows.items() if name != "Categoría") for column in range(3)]
        self.assertEqual([525, 260, 785], total)

    def test_check_accepts_the_repository_removals(self):
        self.regenerate()
        output = self.check_output()
        for row_id in REMOVED_ROWS:
            self.assertNotIn(row_id + ":", output)

    def test_check_rejects_a_removal_without_its_marker(self):
        self.set_row("AC-SYS-021", notes="sin marca")
        self.assertIn("AC-SYS-021: impl=removed_upstream needs the removal marker", self.check_output())

    def test_check_rejects_a_marker_on_a_row_that_is_not_removed(self):
        self.set_row("AC-ASK-016", notes=MARKER)
        self.assertIn("AC-ASK-016: the removal marker needs impl=removed_upstream", self.check_output())

    def test_check_rejects_a_removal_that_is_not_validation_documented(self):
        self.set_row("AC-SYS-021", validation="oracle")
        self.assertIn("AC-SYS-021: impl=removed_upstream needs validation=documented", self.check_output())

    def test_check_rejects_a_removed_row_still_mapped_to_a_spec(self):
        self.regenerate()
        self.set_row("AC-ASK-016", impl="removed_upstream", validation="documented", notes=MARKER)
        self.assertIn("AC-ASK-016: contract-map.tsv does not show it as removed upstream (regenerate it)", self.check_output())

    def test_check_rejects_a_removed_row_that_is_also_excluded(self):
        self.set_row("AC-SYS-021", notes=MARKER + " EXCLUIDA (autorizada por el Owner)")
        self.assertIn("AC-SYS-021: a removed row cannot also be excluded", self.check_output())

    def test_applying_a_comparison_keeps_a_removed_row(self):
        os.makedirs(os.path.join(self.root, "cases"))
        compare = os.path.join(self.root, "compare")
        os.makedirs(compare)
        self.write("compare/sys.tsv", "row_id\tstatus\tcovered\tmissing\tcases\topen_q\tnote\nAC-SYS-021\tpending\t-\tall\t-\t-\t-\n")
        self.set_row("AC-SYS-021", validation="oracle")  # so that only removed_upstream can keep the row
        before = self.fields(INVENTORY, "AC-SYS-021")
        subprocess.run([sys.executable, "-I", os.path.join(self.root, "tools/parity/apply_comparison.py"), compare, "--apply"],
                       check=True, capture_output=True, text=True)
        self.assertEqual(before, self.fields(INVENTORY, "AC-SYS-021"))


class RemovedRowsInTheTraceabilityMatrix(unittest.TestCase):
    def test_a_removed_row_has_no_rust_code(self):
        tool = os.path.join(REPO, "tools/parity/reconcile_matrix.py")
        matrix = subprocess.run([sys.executable, "-I", tool, "--before", os.path.join(REPO, INVENTORY)], check=True,
                                capture_output=True, text=True).stdout
        code = {line.split("\t")[0]: line.split("\t")[2] for line in matrix.splitlines()}
        self.assertEqual(("-", "-"), (code["AC-SYS-021"], code["AC-EVT-021"]))


class RemovalEvidence(unittest.TestCase):
    def upstream_with_filters_of_20_lines(self):
        root = tempfile.mkdtemp(prefix="rakka-evidence-")
        self.addCleanup(shutil.rmtree, root, ignore_errors=True)
        os.makedirs(os.path.join(root, os.path.dirname(FILTERS)))
        with open(os.path.join(root, FILTERS), "w", encoding="utf-8") as filters:
            filters.write("filter\n" * 20)
        return root

    def test_evidence_inside_the_upstream_file_is_accepted(self):
        self.assertIsNone(removal_evidence_problem({"notes": MARKER}, self.upstream_with_filters_of_20_lines()))

    def test_evidence_beyond_the_end_of_the_file_is_rejected(self):
        row = {"notes": MARKER.replace(":19", ":19,21")}
        self.assertEqual(FILTERS + ":21 does not exist in upstream/pekko",
                         removal_evidence_problem(row, self.upstream_with_filters_of_20_lines()))


if __name__ == "__main__":
    unittest.main()
