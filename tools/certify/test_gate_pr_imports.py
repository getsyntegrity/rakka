"""Smoke test of the external PR gate: each module imports without side effects and exposes the names its sibling uses."""
import importlib, os, shutil, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
EXPECTED_NAMES = {
    "_common": ("BRANCH", "PEKKO_PATH", "REFERENCES", "run", "git", "save", "load", "alive", "init_pekko", "detach", "stamp"),
    "gate_pr": ("options", "latest", "start", "run_gate", "status", "result", "PR_TARGET_SECONDS", "PR_OPERATIVE_SECONDS", "PR_ABSOLUTE_SECONDS"),
}


class ModulesImport(unittest.TestCase):
    def test_each_module_imports_and_exposes_the_names_the_certification_tooling_uses(self):
        for module_name, names in EXPECTED_NAMES.items():
            module = importlib.import_module(module_name)
            self.assertEqual(os.path.dirname(os.path.abspath(module.__file__)), HERE, module_name)
            for name in names:
                self.assertTrue(hasattr(module, name), f"{module_name}.{name}")

    def test_importing_creates_no_files_and_starts_no_process(self):
        # Imported from a copy in an empty directory that is also the cwd: HERE may already hold gate-runs/ from a certification in progress.
        saved_cwd, saved_path = os.getcwd(), list(sys.path)
        saved_modules = {name: sys.modules.get(name) for name in EXPECTED_NAMES}
        with tempfile.TemporaryDirectory() as isolated:
            try:
                for module_name in EXPECTED_NAMES:
                    sys.modules.pop(module_name, None)
                    shutil.copy(os.path.join(HERE, module_name + ".py"), isolated)
                before = set(os.listdir(isolated))
                sys.path.insert(0, isolated)
                os.chdir(isolated)
                for module_name in EXPECTED_NAMES:
                    module = importlib.import_module(module_name)
                    self.assertEqual(os.path.dirname(os.path.realpath(module.__file__)), os.path.realpath(isolated), module_name)
                self.assertEqual(set(os.listdir(isolated)) - before - {"__pycache__"}, set())
                self.assertFalse(os.path.exists(os.path.join(isolated, "gate-runs")))
            finally:
                os.chdir(saved_cwd)
                sys.path[:] = saved_path
                for name, module in saved_modules.items():
                    sys.modules.pop(name, None)
                    if module is not None:
                        sys.modules[name] = module

if __name__ == "__main__":
    unittest.main()
