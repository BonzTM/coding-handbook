"""Exercise both sides of the routing budget and of the scope of a finding."""

from checks.budget import check_budget, measure
from checks.handbook import ROUTES, blocks
from checks.test_checks import Scratch


class BudgetTests(Scratch):
    def test_a_row_counts_each_page_once_with_its_instructions(self) -> None:
        self.write("go/big.md", "x" * 30_000)
        self.write("go/small.md", "x" * 5_000)
        self.write("go/tool.yml", "x" * 90_000)
        row = "| [cache](small.md#keys) | [a](big.md), [b](big.md#more), [c](tool.yml) | `x.md` | {} |"
        header = f"## Change Routing\n{ROUTES}\n|---|---|---|---|\n"
        rules = self.write("go/AGENTS.md", header + row.format("test"))
        rows = measure(self.root, [self.root / "go"])
        self.assertEqual([(row.pages, row.change) for row in rows], [(3, "cache")])
        self.assertEqual(rows[0].size, 35_000 + rules.stat().st_size)
        self.assertEqual(check_budget(rows), [])
        self.write("go/more.md", "x" * 5_000)
        rules.write_text(header + row.format("[d](more.md)"), encoding="utf-8")
        found = check_budget(measure(self.root, [self.root / "go"]))
        self.assertIn("go/AGENTS.md row 'cache': 40.2 KB, 4 pages; the limit is 40 KB", found)

    def test_a_finding_blocks_only_its_own_scope(self) -> None:
        for problem in ("golang/README.md x", "golang: x", "platform/events.md x", "verify.yml x"):
            self.assertTrue(blocks(problem, "golang"), problem)
        for problem in ("csharp/README.md x", "csharp: x", "csharp CI template x", "godot/a x"):
            self.assertFalse(blocks(problem, "golang"), problem)
