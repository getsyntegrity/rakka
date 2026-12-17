#!/usr/bin/env python3
"""The root README is English: the generator rewrites its decision counts in English, check.py validates its inventory statistics
in English (Spanish wording stays accepted), and the Spanish documents keep their Spanish counts and checks.

Runs in a temporary copy of the package; the real repository is never modified. The copy has no `upstream/pekko`, so check.py also
reports that one prerequisite; these tests look only at the README lines.
"""
import os, re, subprocess, sys, unittest
from package_sandbox import PackageSandbox, OWNER_FILE

ENGLISH_COUNTS = r"\d+ decisions: \d+ blocking, \d+ proposed, \d+ accepted, \d+ accepted with changes, \d+ rejected"
SPANISH_COUNTS = r"\d+ decisiones: \d+ bloqueantes, \d+ propuestas, \d+ aceptadas, \d+ aceptadas con cambios, \d+ rechazadas"
ROWS = r"(\d+) rows \((\d+) Classic, (\d+) Typed\)"


class ReadmeEnglishStatistics(PackageSandbox):
    def check_output(self):
        return subprocess.run([sys.executable, "-I", os.path.join(self.root, "tools/package/check.py")], cwd=self.root, capture_output=True, text=True,
                              env=dict(os.environ, RAKKA_PACKAGE_ROOT=self.root)).stdout

    def test_generator_rewrites_english_counts_in_readme_and_spanish_counts_elsewhere(self):
        self.append(OWNER_FILE, "Q-X-10\taccepted\t2030-01-02\ttest-owner\taceptar\n")
        self.regenerate()
        self.assertRegex(self.read("README.md"), ENGLISH_COUNTS)
        self.assertNotRegex(self.read("README.md"), SPANISH_COUNTS)
        self.assertIn(re.search(r"(\d+) proposed, 1 accepted", self.read("README.md")).group(1) + " propuestas, 1 aceptadas", self.read("docs/decisions.md"))
        self.assertRegex(self.read("docs/implementation-order.md"), SPANISH_COUNTS)

    def test_a_current_english_readme_passes_the_readme_checks(self):
        self.regenerate()
        self.assertNotIn("README.md:", self.check_output())

    def test_stale_english_statistics_are_reported(self):
        self.regenerate()
        text = self.read("README.md")
        rows, classic, typed = re.search(ROWS, text).groups()
        text = text.replace(f"{rows} rows ({classic} Classic", f"{int(rows) + 1} rows ({classic} Classic")
        text = re.sub(r"(\d+) `extracted` and", lambda m: f"{int(m.group(1)) + 1} `extracted` and", text)
        text = re.sub(r"(\d+) decisions:", lambda m: f"{int(m.group(1)) + 1} decisions:", text)
        self.write("README.md", text)
        output = self.check_output()
        for stale in ("README.md: stale count", "README.md: stale extracted/listed", "README.md: stale decision counts"):
            self.assertIn(stale, output)

    def test_spanish_readme_wording_is_still_accepted(self):
        self.regenerate()
        text = self.read("README.md")
        text = text.replace(" rows (", " filas (").replace("` and ", "` y ")
        text = re.sub(ENGLISH_COUNTS, lambda m: "{} decisiones: {} bloqueantes, {} propuestas, {} aceptadas, {} aceptadas con cambios, {} rechazadas".format(*re.findall(r"\d+", m.group(0))), text)
        self.write("README.md", text)
        self.assertNotIn("README.md:", self.check_output())

    def test_spanish_documents_keep_their_spanish_checks(self):
        self.regenerate()
        self.write("docs/implementation-order.md", re.sub(r"\d+ filas del inventario", "1 filas del inventario", self.read("docs/implementation-order.md"), count=1))
        self.assertIn("docs/implementation-order.md: stale count", self.check_output())


if __name__ == "__main__":
    unittest.main()
