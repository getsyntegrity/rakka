import contextlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_bilingual import check, main  # noqa: E402

DOC = "# STR-001 — {title}\n\n- M1 {title}, Q-X-8, [peer](peer.md)\n\n| ID | {title} |\n|---|---|\n| M2 | x |\n"


def model(locale, title):
    return {
        "schema_version": 1,
        "diagram_type": "architecture",
        "meta": {"title": f"ARC-001 — {title}", "locale": locale,
                 "output": f"docs/shared/architecture/generated/{locale}/arc-001.html"},
        "components": [{"id": "a", "type": "backend", "label": title, "sublabel": "M1"},
                       {"id": "b", "type": "backend", "label": title}],
        "connections": [{"id": "a-b", "from": "a", "to": "b", "label": title}],
    }


class CheckBilingualTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.repo = Path(temporary.name)
        self.write("docs/decisions/register.tsv", "id\ttitle\nQ-X-8\tTyped\n")
        for locale, title in (("en", "Actors"), ("es", "Actores")):
            self.write(f"docs/{locale}/page.md", DOC.format(title=title))
            self.write(f"docs/{locale}/peer.md", "# Peer\n")
            self.write(self.model_path(locale), json.dumps(model(locale, title)))

    def model_path(self, locale):
        return f"docs/shared/architecture/models/{locale}/arc-001.json"

    def write(self, path, text):
        target = self.repo / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")

    def edit(self, path, old, new):
        text = (self.repo / path).read_text(encoding="utf-8")
        self.assertIn(old, text)
        self.write(path, text.replace(old, new, 1))

    def assertReports(self, fragment):
        errors = check(self.repo)
        self.assertTrue(any(fragment in e for e in errors), f"{fragment!r} not in {errors}")

    def test_equivalent_translations_pass(self):
        self.assertEqual([], check(self.repo))

    def test_document_without_counterpart(self):
        self.write("docs/en/extra.md", "# Extra\n")
        self.assertReports("unmatched pairs")

    def test_wrong_model_locale(self):
        self.edit(self.model_path("es"), '"locale": "es"', '"locale": "en"')
        self.assertReports("Locale mismatch")

    def test_different_relationship(self):
        self.edit(self.model_path("es"), '"to": "b"', '"to": "a"')
        self.assertReports("Model mismatch")

    def test_field_present_in_one_language_only(self):
        self.edit(self.model_path("es"), '"to": "b"', '"to": "b", "variant": "dashed"')
        self.assertReports("Model mismatch")

    def test_identifier_changed_inside_a_translated_label(self):
        self.edit(self.model_path("es"), '"sublabel": "M1"', '"sublabel": "M4"')
        self.assertReports("Model mismatch")

    def test_output_outside_its_language(self):
        self.edit(self.model_path("es"), "generated/es/", "generated/en/")
        self.assertReports("Output mismatch")

    def test_model_title_names_another_model(self):
        for locale in ("en", "es"):
            self.edit(self.model_path(locale), "ARC-001", "ARC-002")
        self.assertReports("Title id mismatch")

    def test_document_identifier_differs(self):
        self.edit("docs/es/page.md", "M1", "M3")
        self.assertReports("Identifier mismatch")

    def test_ratified_platform_decision_differs(self):
        for locale, decision in (("en", "D-PR-3"), ("es", "D-PR-4")):
            self.edit(f"docs/{locale}/page.md", "M1", f"M1 {decision}")
        self.assertReports("Identifier mismatch")

    def test_adr_and_ratified_milestone_identifiers_differ(self):
        for en, es in (("ADR-0001", "ADR-0002"), ("DEV-W", "DEV-CQRS"), ("PROD-1", "PROD-2")):
            with self.subTest(en):
                self.setUp()
                self.edit("docs/en/page.md", "M1", f"M1 {en}")
                self.edit("docs/es/page.md", "M1", f"M1 {es}")
                self.assertReports("Identifier mismatch")

    def test_translation_drops_a_table_row(self):
        self.edit("docs/es/page.md", "| M2 | x |\n", "M2\n")
        self.assertReports("Structure mismatch")

    def test_link_target_differs(self):
        self.edit("docs/es/page.md", "(peer.md)", "(page.md)")
        self.assertReports("Link mismatch")

    def test_broken_relative_link(self):
        for locale in ("en", "es"):
            self.edit(f"docs/{locale}/page.md", "(peer.md)", "(missing.md#part)")
        self.assertReports("Broken link")

    def test_unregistered_decision(self):
        for locale in ("en", "es"):
            self.edit(f"docs/{locale}/page.md", "Q-X-8", "Q-X-999")
        self.assertReports("Unknown decision")

    def append(self, path, text):
        for locale in ("en", "es"):
            target = self.repo / f"docs/{locale}/{path}"
            self.write(target, target.read_text(encoding="utf-8") + text)

    def test_locale_and_output_outside_meta_are_compared(self):
        ignored = []
        for field in ("locale", "output"):
            changed = model("es", "Actores")
            changed["connections"][0][field] = "x"
            self.write(self.model_path("es"), json.dumps(changed))
            if not any("Model mismatch" in e for e in check(self.repo)):
                ignored.append(field)
        self.assertEqual([], ignored)

    def test_unregistered_decision_in_a_model(self):
        for locale in ("en", "es"):
            self.edit(self.model_path(locale), '"sublabel": "M1"', '"sublabel": "M1 Q-X-999"')
        self.assertReports("Unknown decision")

    def test_nested_list_depth_differs(self):
        self.edit("docs/en/page.md", "| M2 | x |\n", "| M2 | x |\n\n- a\n  - b\n    - c\n")
        self.edit("docs/es/page.md", "| M2 | x |\n", "| M2 | x |\n\n- a\n  - b\n  - c\n")
        self.assertReports("Structure mismatch")

    def test_translation_drops_an_alternative_list_marker(self):
        ignored = []
        for marker in ("*", "+"):
            self.write("docs/en/peer.md", f"# Peer\n\n{marker} x\n")
            self.write("docs/es/peer.md", "# Peer\n\nx\n")
            if not any("Structure mismatch" in e for e in check(self.repo)):
                ignored.append(marker)
        self.assertEqual([], ignored)

    def test_translation_drops_a_parenthesis_numbered_item(self):
        self.write("docs/en/peer.md", "# Peer\n\n1) x\n")
        self.write("docs/es/peer.md", "# Peer\n\nx\n")
        self.assertReports("Structure mismatch")

    def test_links_with_titles_and_angle_brackets_are_validated(self):
        self.append("page.md", '\n[a](missing.md "T") [b](<peer.md>) [c](<missing page.md>)\n')
        broken = [e for e in check(self.repo) if e.startswith("Broken link")]
        self.assertEqual(4, len(broken), broken)
        self.assertFalse([e for e in broken if "peer.md" in e])

    def test_broken_reference_definition(self):
        self.append("page.md", "\n[a][ref]\n\n[ref]: missing.md\n")
        self.assertReports("Broken link")


PAIRS = ["vision/vision.md", "architecture/principles.md",
         "architecture/documentation.md", "architecture/migration.md"]
MODELS = "docs/shared/architecture/models"


class PartialAndStrictTest(unittest.TestCase):
    """N-1 to N-9 of docs/owner-batch-02.md: a complete repository, then one thing removed."""
    write = CheckBilingualTest.write
    model_path = CheckBilingualTest.model_path

    def setUp(self):
        CheckBilingualTest.setUp(self)
        for locale, title in (("en", "Actors"), ("es", "Actores")):
            for name in PAIRS:
                self.write(f"docs/{locale}/{name}", "# X\n")
            second = json.dumps(model(locale, title)).replace("arc-001", "arc-002")
            self.write(f"{MODELS}/{locale}/arc-002.json", second.replace("ARC-001", "ARC-002"))

    def remove(self, *paths):
        for path in paths:
            target = self.repo / path
            shutil.rmtree(target) if target.is_dir() else target.unlink()

    def assertRun(self, argv, code, *fragments):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(code, main(argv, self.repo), output.getvalue())
        for fragment in fragments:
            self.assertIn(fragment, output.getvalue())

    def test_complete_repository_passes_both_modes(self):
        for argv in ([], ["--strict"]):
            self.assertRun(argv, 0)

    def test_partial_mode_skips_a_tree_absent_in_both_languages(self):
        self.remove("docs/en", "docs/es", MODELS)
        self.assertRun([], 0)

    def test_n1_strict_without_any_tree(self):
        self.remove("docs/en", "docs/es", MODELS)
        self.assertRun(["--strict"], 1, "docs/en/vision/vision.md", "docs/es/vision/vision.md",
                       "models/en/arc-001.json", "models/es/arc-001.json")

    def test_n2_strict_without_models(self):
        self.remove(MODELS)
        self.assertRun(["--strict"], 1, "models/en/arc-001.json", "models/es/arc-002.json")

    def test_n3_strict_without_one_model(self):
        self.remove(f"{MODELS}/es/arc-002.json")
        self.assertRun(["--strict"], 1, "Missing required file", "models/es/arc-002.json")

    def test_n4_one_document_tree_absent(self):
        self.remove("docs/es")
        for argv in ([], ["--strict"]):
            self.assertRun(argv, 1, "unmatched pairs")

    def test_n5_both_document_trees_empty(self):
        self.remove("docs/en", "docs/es")
        (self.repo / "docs/en").mkdir()
        (self.repo / "docs/es").mkdir()
        for argv in ([], ["--strict"]):
            self.assertRun(argv, 1, "unmatched pairs")

    def test_n6_to_n9_strict_without_a_required_pair(self):
        for name in PAIRS:
            with self.subTest(name):
                self.setUp()
                self.remove(f"docs/en/{name}", f"docs/es/{name}")
                self.assertRun(["--strict"], 1, f"docs/en/{name}", f"docs/es/{name}")

    def test_strict_names_missing_directories_without_empty_pair_lists(self):
        self.remove("docs/en", "docs/es", MODELS)
        errors = check(self.repo, strict=True)
        self.assertFalse([e for e in errors if e.endswith(": []")], errors)
        for folder in ("docs/en", "docs/es", f"{MODELS}/en", f"{MODELS}/es"):
            self.assertIn(f"Missing directory: {self.repo / folder}", errors)


if __name__ == "__main__":
    unittest.main()
