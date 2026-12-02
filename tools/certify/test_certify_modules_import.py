"""Smoke test of the versioned certification helpers: each module imports without side effects and exposes the names its sibling modules use."""
import importlib, os, sys, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
EXPECTED_NAMES = {
    "_common": ("BRANCH", "PEKKO_PATH", "REFERENCES", "run", "git", "save", "load", "alive", "init_pekko", "detach", "stamp"),
    "gate_pr": ("options", "latest", "start", "run_gate", "status", "result", "PR_BUDGET_MAX_SECONDS"),
    "post_merge": ("main",),
}


class ModulesImport(unittest.TestCase):
    def test_each_module_imports_and_exposes_the_names_the_certification_tooling_uses(self):
        for module_name, names in EXPECTED_NAMES.items():
            module = importlib.import_module(module_name)
            self.assertEqual(os.path.dirname(os.path.abspath(module.__file__)), HERE, module_name)
            for name in names:
                self.assertTrue(hasattr(module, name), f"{module_name}.{name}")

    def test_importing_creates_no_files_and_starts_no_process(self):
        before = set(os.listdir(HERE))
        for module_name in EXPECTED_NAMES:
            sys.modules.pop(module_name, None)
            importlib.import_module(module_name)
        self.assertEqual(set(os.listdir(HERE)) - before - {"__pycache__"}, set())
        self.assertFalse(os.path.exists(os.path.join(HERE, "gate-runs")))


if __name__ == "__main__":
    unittest.main()
