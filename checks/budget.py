"""Measure what an agent reads for one Change Routing row. CONTRIBUTING.md owns the limit."""

import re
from dataclasses import dataclass
from pathlib import Path

from checks.links import destination, links, prose

CODE = re.compile(r"`([^`\s]+)`")
LIMIT = 40_000
SHOWN = 5


@dataclass(frozen=True, order=True)
class Row:
    size: int
    instructions: Path
    change: str
    pages: int

    def __str__(self) -> str:
        return f"{self.instructions} row '{self.change}': {self.size / 1000:.1f} KB, {self.pages} pages"


def routed_pages(instructions: Path, row: str) -> set[Path]:
    """Find the pages that a row links or names in backticks, and the page that holds the row."""
    names = [*links(row)[0], *CODE.findall(row)]
    targets = {destination(instructions, name.partition("#")[0]) for name in names}
    return {page for page in targets if page.suffix == ".md" and page.is_file()} | {instructions}


def measure(root: Path, domains: list[Path]) -> list[Row]:
    rows: list[Row] = []
    for domain in domains:
        instructions = domain / "AGENTS.md"
        section = prose(instructions).partition("## Change Routing\n")[2].split("\n## ", 1)[0]
        for line in [text for text in section.splitlines() if text.startswith("|")][2:]:
            pages = routed_pages(instructions, line)
            size = sum(page.stat().st_size for page in pages)
            change = re.sub(
                r"\[([^\]]+)\]\([^)]*\)", r"\1", line.strip("|").split("|", 1)[0].strip()
            )
            rows.append(Row(size, instructions.relative_to(root), change, len(pages)))
    return sorted(rows, reverse=True)


def check_budget(rows: list[Row]) -> list[str]:
    return [f"{row}; the limit is {LIMIT / 1000:.0f} KB" for row in rows if row.size > LIMIT]
