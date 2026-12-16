import hashlib
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from generate import generate  # noqa: E402


def sha(data):
    return hashlib.sha256(data).hexdigest()


class GenerateTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.repo = Path(temporary.name)
        model = self.repo / "docs/shared/architecture/models/en/arc-001.json"
        model.parent.mkdir(parents=True)
        model.write_text("{}")
        self.archive = self.repo / "archify.zip"
        with zipfile.ZipFile(self.archive, "w") as bundle:
            bundle.writestr("archify/bin/archify.mjs", "")
        self.lock = {"archive_sha256": sha(self.archive.read_bytes()),
                     "outputs": {"en/arc-001.html": sha(b"html")}}
        self.rendered = []

    def render(self, repo, cli, model, output):
        self.assertTrue(cli.is_file())
        self.rendered.append(model)
        output.write_bytes(b"html")

    def run_generate(self):
        return generate(self.repo, self.archive, self.lock, self.render)

    def test_reproduced_output_passes(self):
        self.assertEqual([], self.run_generate())
        self.assertEqual(b"html", (self.repo / "docs/shared/architecture/generated/en/arc-001.html").read_bytes())

    def test_unpinned_archive_is_never_executed(self):
        self.lock["archive_sha256"] = sha(b"other")
        self.assertIn("Archive mismatch", self.run_generate()[0])
        self.assertEqual([], self.rendered)

    def test_different_output(self):
        self.lock["outputs"]["en/arc-001.html"] = sha(b"other")
        self.assertIn("Output mismatch: en/arc-001.html", self.run_generate()[0])

    def test_locked_output_without_a_model(self):
        self.lock["outputs"]["es/arc-001.html"] = sha(b"html")
        self.assertIn("Output mismatch: es/arc-001.html", self.run_generate()[0])


if __name__ == "__main__":
    unittest.main()
