"""Exercise both sides of the handbook's structure and link rules."""

import tempfile
import unittest
from pathlib import Path

from checks.handbook import ROUTES, check_domain, check_fixtures, check_renovate, check_routes
from checks.links import check_links

ROUTE_HEADER = f"## Change Routing\n{ROUTES}\n|---|---|---|---|\n"


class Scratch(unittest.TestCase):
    """Give each test its own folder."""

    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()

    def write(self, name: str, text: str) -> Path:
        file = self.root / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")
        return file


class LinkTests(Scratch):
    def problems(self, text: str, name: str = "README.md") -> list[str]:
        page = self.write(name, text)
        files = {file for file in self.root.rglob("*") if file.is_file()}
        return [error.removeprefix(f"{name} ") for error in check_links(self.root, {page, *files})]

    def test_missing_anchor_and_target(self) -> None:
        text = "# Local Route\n[good](#local-route) [bad](#changed) [bad](absent.md)\n"
        fenced = "```md\n[example](not-a-real-path)\n```\n"
        self.assertEqual(
            self.problems(text + fenced), ["missing heading #changed", "missing target absent.md"]
        )

    def test_titled_reference_and_html_links(self) -> None:
        self.write("page.md", "# Page\n")
        good = '[a](page.md "title") [b][page] <a href="page.md">c</a>\n\n[page]: page.md\n'
        self.assertEqual(self.problems(good), [])
        for bad in ('[a](absent.md "title")', "[a][x]\n\n[x]: absent.md", '<a href="absent.md">'):
            with self.subTest(bad=bad):
                self.assertEqual(self.problems(bad), ["missing target absent.md"])
        self.assertEqual(self.problems("[a][x]"), ["undefined link reference [x]"])
        self.assertEqual(self.problems("`matrix[a][b]`"), [])

    def test_template_links_must_survive_installation(self) -> None:
        self.write("golang/quality/testing.md", "# Testing\n")
        self.write("platform/events.md", "# Events\n")
        name = "golang/templates/project-contributing.md"
        good = "[a](<HANDBOOK_URL>) [b](<HANDBOOK_URL>/quality/testing.md#testing)\n"
        shared = "[c](<HANDBOOK_URL>/../platform/events.md) [d](<REPO_URL>/issues)\n"
        self.assertEqual(self.problems(good + shared, name), [])
        self.write("golang/templates/env", "KEY=value\n")
        index = "| [env](env) | `.env.example` | doc |\n"
        self.write("golang/templates/README.md", index)
        self.assertEqual(self.problems("[a](.env.example)", name), [])
        self.assertIn("missing", self.problems("[a](.env)", name)[0])
        self.assertIn("dead", self.problems("[a](../quality/testing.md)", name)[0])
        self.assertIn("missing", self.problems("[a](<HANDBOOK_URL>/quality/x.md)", name)[0])
        self.assertIn("must be", self.problems("See `<handbook-url>`.", name)[0])


class StructureTests(Scratch):
    def test_missing_proof_or_empty_routes(self) -> None:
        self.assertTrue(check_routes(ROUTE_HEADER))
        self.assertTrue(check_routes(ROUTE_HEADER + "| endpoint | code | API |  |"))
        self.assertFalse(check_routes(ROUTE_HEADER + "| endpoint | code | API | test |"))

    def test_routes_name_existing_documents(self) -> None:
        self.write("recipes/add-metric.md", "# Metric\n")
        row = ROUTE_HEADER + "| metric | `recipes/{}`, `docs/own.md` | code | test |"
        self.assertEqual(check_routes(row.format("add-metric.md"), self.root), [])
        self.assertEqual(
            check_routes(row.format("absent.md"), self.root),
            ["route names missing recipes/absent.md"],
        )

    def test_new_handbook_needs_instructions_and_root_routes(self) -> None:
        guide = self.write("elixir/README.md", "# Elixir\n")
        self.assertEqual(
            check_domain(self.root, self.root / "elixir", {guide}), ["has no AGENTS.md"]
        )
        rules = self.write("elixir/AGENTS.md", ROUTE_HEADER + "| a | b | c | d |")
        indexes = {
            self.write(f"elixir/{folder}/README.md", "# Index\n")
            for folder in ("checklists", "recipes", "templates", "decisions")
        }
        self.write("AGENTS.md", "")
        self.write("README.md", "")
        files = {guide, rules, *indexes}
        errors = check_domain(self.root, self.root / "elixir", files)
        self.assertEqual(errors, ["AGENTS.md does not list it", "README.md does not list it"])
        self.write("AGENTS.md", "Read `elixir/AGENTS.md`.")
        self.write("README.md", "- `elixir/` - services")
        self.assertEqual(check_domain(self.root, self.root / "elixir", files), [])

    def test_platform_fixture_copies_must_match(self) -> None:
        original = self.write("platform/fixtures/event.json", "{}")
        copy = self.write("golang/reference/worker/testdata/platform-fixtures/event.json", "{}")
        self.assertFalse(check_fixtures(self.root, {original, copy}))
        copy.write_text('{"id": 1}')
        self.assertIn("differs", check_fixtures(self.root, {original, copy})[0])
        original.unlink()
        self.assertIn("no platform fixture", check_fixtures(self.root, {copy})[0])

    def test_each_language_needs_an_update_group(self) -> None:
        self.write("renovate.json", '{"packageRules": [{"matchFileNames": ["golang/**"]}]}')
        self.assertEqual(check_renovate(self.root, ["golang"]), [])
        self.assertIn("rust/**", check_renovate(self.root, ["golang", "rust"])[0])
