"""Exercise both sides of the handbook's verification rules."""

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from checks.handbook import (
    check_fixtures,
    check_links,
    check_routes,
    projects,
    same_file,
    verify_makefile,
)


class DocumentationTests(unittest.TestCase):
    def test_missing_anchor_and_target(self) -> None:
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            page = root / "README.md"
            page.write_text(
                "# Local Route\n[good](#local-route) [bad](#changed) [bad](absent.md)\n"
                "```md\n[example](not-a-real-path)\n```\n",
                encoding="utf-8",
            )
            errors = check_links(root, {page})
            self.assertEqual(len(errors), 2)
            self.assertIn("#changed", errors[0])
            self.assertIn("absent.md", errors[1])

    def test_missing_proof_or_empty_routes(self) -> None:
        header = (
            "## Change Routing\n| Change Type | Start Here | Also Update | Verify Or Confirm |\n"
            "|---|---|---|---|\n"
        )
        self.assertTrue(check_routes(header))
        self.assertTrue(check_routes(header + "| endpoint | code | API |  |"))
        self.assertFalse(check_routes(header + "| endpoint | code | API | test |"))


class TemplateTests(unittest.TestCase):
    def test_detects_divergent_copy(self) -> None:
        with tempfile.TemporaryDirectory() as scratch:
            template = Path(scratch)
            copy = template / "reference"
            copy.mkdir()
            (template / "gate").write_text("check")
            (copy / "gate").write_text("check")
            same_file(copy, template, "gate")
            (copy / "gate").write_text("skip")
            with self.assertRaisesRegex(ValueError, "differs"):
                same_file(copy, template, "gate")

    def test_platform_fixture_copies_must_match(self) -> None:
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            original = root / "platform/fixtures/event.json"
            copy = root / "golang/reference/worker/testdata/platform-fixtures/event.json"
            for file in (original, copy):
                file.parent.mkdir(parents=True)
                file.write_text("{}")
            self.assertFalse(check_fixtures(root, {original, copy}))
            copy.write_text('{"id": 1}')
            self.assertIn("differs", check_fixtures(root, {original, copy})[0])
            original.unlink()
            self.assertIn("no platform fixture", check_fixtures(root, {copy})[0])

    def test_an_unused_formatter_target_does_not_count(self) -> None:
        with tempfile.TemporaryDirectory() as scratch:
            source = Path(scratch)
            (source / "Makefile").write_text(
                "verify: tidy-check lint vet test race vuln build # fmt-check\nfmt-check: \n"
            )
            with self.assertRaisesRegex(ValueError, "missing"):
                verify_makefile(source, "golang")


class FormatterTests(unittest.TestCase):
    def test_go_formatting_rejects_diff_and_tool_failure(self) -> None:
        with tempfile.TemporaryDirectory() as scratch:
            tool = Path(scratch) / "go"
            tool.write_text(
                '#!/bin/sh\n[ "$*" = "tool golangci-lint fmt --diff" ] || exit 99\n'
                'case "$PROBE" in diff) echo patch ;; error) echo failure >&2; exit 2 ;; esac\n',
                encoding="utf-8",
            )
            tool.chmod(0o700)
            root = Path(__file__).resolve().parents[1] / "golang"
            for folder in [root / "templates", *projects(root)]:
                for case in ("clean", "diff", "error"):
                    with self.subTest(folder=folder, case=case):
                        result = subprocess.run(
                            ["make", "fmt-check"],  # noqa: S607 -- controlled PATH contains only the stub and OS defaults
                            cwd=folder,
                            capture_output=True,
                            env={"PATH": scratch + os.pathsep + os.defpath, "PROBE": case},
                            check=False,
                            timeout=10,
                        )
                        self.assertEqual(result.returncode == 0, case == "clean", result.stderr)
