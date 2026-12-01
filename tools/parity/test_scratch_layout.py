"""The scratch workspace of a mutant keeps the layout the crate was written for: sources reach outside the crate through `../../` (`include_str!`, `CARGO_MANIFEST_DIR`).
A missing file there is an infrastructure fault that rustc reports as a compile error, so it would be filed as the mutant's BUILD_ERROR."""
import filecmp
import os
import re
import stat
import tempfile
import unittest

import check_divergence as cd

INCLUDE = re.compile(r'include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)')
FROM_MANIFEST = re.compile(r'include_(?:str|bytes)!\(\s*concat!\(\s*env!\("CARGO_MANIFEST_DIR"\),\s*"([^"]+)"\s*\)\s*\)')
RUNTIME_JOIN = re.compile(r'\.join\(\s*"(\.\./\.\./[^"]+)"\s*\)')


def outside_references(crate_directory, files):
    """(file, resolved path) of every compile-time include of `files` that leaves the crate."""
    found = []
    for path in files:
        text = open(path, encoding="utf-8").read()
        for target in INCLUDE.findall(text):
            found.append((path, os.path.normpath(os.path.join(os.path.dirname(path), target))))
        for target in RUNTIME_JOIN.findall(text):      # a runtime read the same way: `PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cases/x")`
            found.append((path, os.path.normpath(os.path.join(crate_directory, target))))
        for target in FROM_MANIFEST.findall(text):
            found.append((path, os.path.normpath(crate_directory + target)))
    return [(path, resolved) for path, resolved in found if not resolved.startswith(crate_directory + os.sep)]


class ScratchLayout(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.scratch = os.path.realpath(self.directory.name)

    def test_the_files_the_crate_includes_from_outside_exist_in_the_scratch_tree_and_are_the_baseline_ones(self):
        work, problem = cd.prepare_scratch_workspace(os.path.join(self.scratch, "a-mutant"))
        self.assertIsNone(problem)
        work = os.path.realpath(work)
        compiled = [os.path.join(directory, name) for subtree in ("src", os.path.join("examples", "classic-parity"))
                    for directory, _dirs, names in os.walk(os.path.join(work, subtree)) for name in names if name.endswith(".rs")]
        compiled += [os.path.join(work, "tests", "common", n) for n in sorted(os.listdir(os.path.join(work, "tests", "common"))) if n.endswith(".rs")]
        compiled += [os.path.join(work, "tests", module[5:] + ".rs") for module, _test in cd.UNIT_MUTANTS.values() if module.startswith("test:")]
        references = outside_references(work, compiled)
        self.assertTrue(any(resolved.endswith("event-bus.txt") for _path, resolved in references), "the scan must see the oracle ids of the examples")
        for path, resolved in references:
            self.assertTrue(os.path.isfile(resolved), f"{os.path.relpath(path, work)} includes {os.path.relpath(resolved, self.scratch)}, which the scratch tree lacks")
            original = os.path.join(cd.ROOT, os.path.relpath(resolved, self.scratch))
            self.assertTrue(filecmp.cmp(resolved, original, shallow=False), f"{resolved} is not the baseline file")

    def test_two_mutants_share_one_read_only_view_of_cases_and_the_original_tree_is_untouched(self):
        for name in ("one", "two"):
            self.assertIsNone(cd.prepare_scratch_workspace(os.path.join(self.scratch, name))[1])
        cases = os.path.join(self.scratch, "cases")
        self.assertTrue(os.path.isdir(cases))
        self.assertFalse(os.path.islink(cases), "a link would make the mutant depend on the main checkout")
        for directory, _dirs, names in os.walk(cases):
            for name in names:
                self.assertEqual(stat.S_IMODE(os.stat(os.path.join(directory, name)).st_mode) & 0o222, 0, f"{name} is writable")
        self.assertEqual(sorted(os.listdir(self.scratch)), ["cases", "one", "two"], "no .partial is left and the corpus is staged once")

    def test_an_interrupted_staging_is_replaced_not_reused(self):
        os.makedirs(os.path.join(self.scratch, "cases.partial"))
        open(os.path.join(self.scratch, "cases.partial", "stale"), "w").close()
        self.assertIsNone(cd.prepare_scratch_workspace(os.path.join(self.scratch, "one"))[1])
        self.assertFalse(os.path.exists(os.path.join(self.scratch, "cases", "stale")))
        self.assertFalse(os.path.exists(os.path.join(self.scratch, "cases.partial")))


if __name__ == "__main__":
    unittest.main()
