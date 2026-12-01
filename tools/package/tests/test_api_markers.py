"""AC-UTIL-019: the sources declare the API markers recorded in docs/evidence/api-markers-util-019.tsv."""
import os, shutil, sys, tempfile, unittest

REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", ".."))
sys.path.insert(0, os.path.join(REPO, "tools/package"))
from api_markers import SOURCES, TABLE, problems

HEADER = "source\tdeclaration\ttreatment\tpekko_marker\tpekko_source\n"


class ApiMarkers(unittest.TestCase):
    def package(self, source, *rows):
        root = tempfile.mkdtemp(prefix="rakka-markers-")
        self.addCleanup(shutil.rmtree, root, ignore_errors=True)
        table = HEADER + "".join(f"lib.rs\t{declaration}\t{treatment}\t-\t-\n" for declaration, treatment in rows)
        for relative, text in ((os.path.join(SOURCES, "lib.rs"), source), (TABLE, table)):
            os.makedirs(os.path.dirname(os.path.join(root, relative)), exist_ok=True)
            with open(os.path.join(root, relative), "w", encoding="utf-8") as target:
                target.write(text)
        return problems(root)

    def test_the_repository_declares_every_recorded_marker(self):
        self.assertEqual([], problems(REPO))

    def test_an_internal_module_that_is_not_hidden_is_reported(self):
        self.assertEqual(["lib.rs: `pub mod clock;` is hidden but is not #[doc(hidden)]"],
                         self.package("pub mod clock;\n", ("pub mod clock;", "hidden")))

    def test_the_hidden_attribute_counts_only_for_the_declaration_it_precedes(self):
        source = "#[doc(hidden)]\npub mod clock;\n/// A switch.\npub mod switch;\n"
        self.assertEqual([], self.package(source, ("pub mod clock;", "hidden"), ("pub mod switch;", "public")))

    def test_a_public_item_that_is_hidden_is_reported(self):
        self.assertEqual(["lib.rs: `pub mod switch;` is public but is #[doc(hidden)]"],
                         self.package("#[doc(hidden)]\npub mod switch;\n", ("pub mod switch;", "public")))

    def test_a_missing_or_repeated_declaration_is_reported(self):
        self.assertEqual(["lib.rs: `pub fn uid(` is declared 2 times, expected once"],
                         self.package("pub fn uid() {}\npub fn uid() {}\n", ("pub fn uid(", "public")))

    def test_a_closed_item_must_not_be_a_trait(self):
        self.assertEqual(["lib.rs: `pub trait Done` is closed but is not a struct or an enum"],
                         self.package("pub trait Done {}\n", ("pub trait Done", "closed")))

    def test_an_item_that_may_change_says_so_in_its_documentation(self):
        self.assertEqual(["lib.rs: `pub trait WallClock` is may-change but its documentation does not say `May change`"],
                         self.package("/// A clock.\npub trait WallClock {}\n", ("pub trait WallClock", "may-change")))


if __name__ == "__main__":
    unittest.main()
