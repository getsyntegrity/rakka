"""check.py requires a contract block heading per inventory row; text outside a heading does not count."""
import os, subprocess, sys, unittest

from package_sandbox import PackageSandbox


class ContractHeadings(PackageSandbox):
    def test_a_row_mentioned_only_outside_its_heading_is_reported(self):
        inventory = self.read("docs/inventory/actor-classic.tsv").splitlines()
        row = inventory[1].split("\t")[0]
        for name in os.listdir(os.path.join(self.root, "docs/inventory/contracts")):
            if name.endswith(".md"):
                path = "docs/inventory/contracts/" + name
                self.write(path, "".join("body " + line.lstrip("#") if line.startswith("#") and row in line else line
                                         for line in self.read(path).splitlines(True)))
        env = dict(os.environ, RAKKA_PACKAGE_ROOT=self.root)
        result = subprocess.run([sys.executable, "-I", os.path.join(self.root, "tools/package/check.py")], env=env, capture_output=True, text=True)
        self.assertIn(f"{row}: no contract block heading", result.stdout)


if __name__ == "__main__":
    unittest.main()
