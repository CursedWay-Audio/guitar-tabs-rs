"""Tests for build-llms.py: llms.txt and llms-full.txt from the mdBook sources."""

import importlib.util
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "build_llms", Path(__file__).with_name("build-llms.py")
)
build_llms = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build_llms)


class BuildLlmsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.src = root / "docs" / "src"
        self.src.mkdir(parents=True)
        (root / "ROADMAP.md").write_text("# Roadmap\n\nNext: crates.io.\n")
        (self.src / "SUMMARY.md").write_text(
            "# Summary\n\n[Introduction](introduction.md)\n\n# Guide\n\n"
            "- [Quick start](quickstart.md)\n- [Roadmap](roadmap.md)\n"
            "- [API reference (rustdoc)](api-reference.md)\n"
        )
        (self.src / "introduction.md").write_text(
            "# Introduction\n\n**guitar-tabs** reads and writes tablature.\n\nMore text.\n"
        )
        (self.src / "quickstart.md").write_text(
            "# Quick start\n\nRun the example.\n\nSee [roadmap](roadmap.md).\n"
        )
        (self.src / "roadmap.md").write_text("{{#include ../../ROADMAP.md}}\n")
        (self.src / "api-reference.md").write_text(
            "# API reference\n\nThe rustdoc: [open](api/guitar_tabs/index.html).\n"
        )
        self.out = root / "book"
        self.out.mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def build(self):
        build_llms.build(self.src, self.out, "https://example.test/book/")
        return (
            (self.out / "llms.txt").read_text(),
            (self.out / "llms-full.txt").read_text(),
        )

    def test_index_links_every_page_with_a_summary_line(self):
        index, _ = self.build()
        self.assertTrue(index.startswith("# guitar-tabs\n"))
        self.assertIn(
            "- [Quick start](https://example.test/book/quickstart.html): Run the example.",
            index,
        )
        self.assertIn("## Guide", index)
        self.assertIn("llms-full.txt", index)

    def test_full_text_inlines_pages_and_resolves_includes(self):
        _, full = self.build()
        self.assertIn("**guitar-tabs** reads and writes tablature.", full)
        self.assertIn("Next: crates.io.", full)
        self.assertNotIn("{{#include", full)
        self.assertLess(full.index("# Introduction"), full.index("# Quick start"))

    def test_relative_links_become_absolute(self):
        _, full = self.build()
        self.assertIn("[roadmap](https://example.test/book/roadmap.html)", full)
        self.assertIn("[open](https://example.test/book/api/guitar_tabs/index.html)", full)


if __name__ == "__main__":
    unittest.main()
