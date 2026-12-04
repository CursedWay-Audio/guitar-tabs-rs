#!/usr/bin/env python3
"""Write llms.txt and llms-full.txt for the mdBook, for agents and other tools.

llms.txt is an index (https://llmstxt.org): one line per page with its URL and
first sentence. llms-full.txt is the whole book as a single Markdown file, with
`{{#include}}` directives resolved and relative links made absolute.

Usage: build-llms.py SRC_DIR OUT_DIR BASE_URL
       (the Pages workflow runs: build-llms.py docs/src docs/book https://.../guitar-tabs-rs/)
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ENTRY = re.compile(r"^\s*(?:-\s+)?\[([^\]]+)\]\(([^)]+\.md)\)\s*$")
PART = re.compile(r"^#\s+(.+)$")
INCLUDE = re.compile(r"\{\{#include\s+([^}:\s]+)(?::(\d*):?(\d*))?\s*\}\}")
LINK = re.compile(r"\]\((?!https?://|#|mailto:)([^)\s]+?)\.md(#[^)]*)?\)")
OTHER_LINK = re.compile(r"\]\((?!https?://|#|mailto:)([^)\s]+)\)")


def summary(src: Path) -> list[tuple[str | None, str, str]]:
    """(part, title, file) for every page in SUMMARY.md, in order."""
    part = None
    pages = []
    for line in (src / "SUMMARY.md").read_text(encoding="utf-8").splitlines():
        if (m := PART.match(line)) and m.group(1) != "Summary":
            part = m.group(1)
        elif m := ENTRY.match(line):
            pages.append((part, m.group(1), m.group(2)))
    return pages


def resolve_includes(text: str, base: Path) -> str:
    def include(m: re.Match) -> str:
        lines = (base / m.group(1)).read_text(encoding="utf-8").splitlines()
        start = int(m.group(2)) - 1 if m.group(2) else 0
        end = int(m.group(3)) if m.group(3) else len(lines)
        return "\n".join(lines[start:end])

    return INCLUDE.sub(include, text)


def absolute_links(text: str, base_url: str) -> str:
    text = LINK.sub(lambda m: f"]({base_url}{m.group(1)}.html{m.group(2) or ''})", text)
    return OTHER_LINK.sub(lambda m: f"]({base_url}{m.group(1)})", text)


def first_sentence(text: str) -> str:
    for block in text.split("\n\n"):
        block = " ".join(block.split())
        if block and not block.startswith(("#", "```", "|", "{{", "<")):
            sentence = re.split(r"(?<=[.!?])\s", block, maxsplit=1)[0]
            return re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", sentence)
    return ""


def build(src: Path, out: Path, base_url: str) -> None:
    base_url = base_url.rstrip("/") + "/"
    index = [
        "# guitar-tabs",
        "",
        "> Tablature and deterministic music generation for Rust: GP7/8, MIDI and",
        "> MusicXML codecs, deterministic edits, style-neutral generation and assessment.",
        "",
        f"The whole book in one file: {base_url}llms-full.txt. "
        f"API reference: {base_url}api/guitar_tabs/index.html.",
    ]
    full = []
    part = object()
    for page_part, title, file in summary(src):
        text = absolute_links(resolve_includes((src / file).read_text(encoding="utf-8"), src), base_url)
        if page_part != part:
            part = page_part
            index += ["", f"## {page_part or 'Overview'}", ""]
        url = f"{base_url}{file[:-3]}.html"
        line = f"- [{title}]({url})"
        if description := first_sentence(text):
            line += f": {description}"
        index.append(line)
        full.append(f"<!-- {url} -->\n\n{text.strip()}\n")
    (out / "llms.txt").write_text("\n".join(index) + "\n", encoding="utf-8")
    (out / "llms-full.txt").write_text("\n---\n\n".join(full), encoding="utf-8")


def main() -> int:
    if len(sys.argv) != 4:
        print(__doc__, file=sys.stderr)
        return 2
    build(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
    return 0


if __name__ == "__main__":
    sys.exit(main())
