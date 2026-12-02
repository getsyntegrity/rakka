"""The redaction mutants are killed by unit tests: Pekko cannot see redaction (approved difference Q-CFG-37/39), so the replay cannot detect them."""
import os
import unittest

import check_divergence as cd

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

REDACTION_UNIT_MUTANTS = {
    "redaction-debug-prints-environment-values": ("config::tests", "debug_of_a_config_and_its_values_hides_environment_values"),
    "redaction-deploy-debug-prints-configured-strings": ("config::tests", "debug_of_a_deploy_hides_environment_values_read_from_its_config"),
    "redaction-deploy-fallback-drops-the-environment-mark": ("config::tests", "a_deploy_keeps_the_environment_mark_of_the_values_it_takes_from_its_fallback"),
    "redaction-slf4j-amend-drops-the-environment-mark": ("config::tests", "adding_the_slf4j_logger_keeps_environment_loggers_hidden"),
}


def rust_sources():
    for base in ("src", "tests"):
        for directory, _, files in os.walk(os.path.join(ROOT, "crates", "rakka-actor", base)):
            for name in files:
                if name.endswith(".rs"):
                    with open(os.path.join(directory, name), encoding="utf-8") as handle:
                        yield handle.read()


class RedactionMutantsRoutedToUnitTests(unittest.TestCase):
    def test_the_four_redaction_mutants_are_unit_mutants_with_their_expected_test(self):
        for name, routing in REDACTION_UNIT_MUTANTS.items():
            self.assertEqual(cd.UNIT_MUTANTS.get(name), routing, name)

    def test_every_unit_mutant_keeps_its_patch_in_the_catalogue(self):
        self.assertEqual([name for name in cd.UNIT_MUTANTS if name not in cd.MUTANTS], [])

    def test_the_expected_test_of_each_redaction_mutant_exists_in_the_crate(self):
        sources = "\n".join(rust_sources())
        missing = [test for _, test in REDACTION_UNIT_MUTANTS.values() if f"fn {test}(" not in sources]
        self.assertEqual(missing, [])


if __name__ == "__main__":
    unittest.main()
