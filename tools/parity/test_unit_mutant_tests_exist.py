"""Every UNIT_MUTANTS entry names a test that exists in crates/rakka-actor, so a renamed or deleted test cannot leave a mutant that no run can detect."""
import os
import re
import unittest

import check_divergence as cd

CRATE = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "crates", "rakka-actor")


def rust_files(base):
    for directory, _, files in os.walk(os.path.join(CRATE, base)):
        for name in files:
            if name.endswith(".rs"):
                yield os.path.join(directory, name)


def defines_function(path, test):
    with open(path, encoding="utf-8") as handle:
        return re.search(rf"\bfn {re.escape(test)}\(", handle.read()) is not None


def files_of(module):
    """The integration test file of `test:<file>` (or its directory), else every source file of the crate library."""
    if module.startswith("test:"):
        stem = os.path.join(CRATE, "tests", module[5:])
        return [path for path in rust_files("tests") if path == stem + ".rs" or path.startswith(stem + os.sep)]
    return list(rust_files("src"))


class EveryUnitMutantNamesAnExistingTest(unittest.TestCase):
    def test_the_expected_test_of_each_entry_is_defined_where_its_module_says(self):
        missing = sorted(name for name, (module, test) in cd.UNIT_MUTANTS.items() if not any(defines_function(path, test) for path in files_of(module)))
        self.assertEqual(missing, [])

    def test_a_test_that_is_not_defined_is_reported(self):
        self.assertFalse(any(defines_function(path, "no_such_test_exists_anywhere") for path in files_of("actor::supervision")))


if __name__ == "__main__":
    unittest.main()
