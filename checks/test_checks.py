"""Exercise both sides of the handbook's verification rules."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from checks.handbook import (
    check_links,
    check_routes,
    projects,
    same_file,
    verify_makefile,
    verify_rust,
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


class RustContractTests(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        handbook = Path(__file__).resolve().parents[1] / "rust"
        self.templates, self.package = root / "templates", root / "exampleservice"
        shutil.copytree(handbook / "templates", self.templates)
        ignored = shutil.ignore_patterns("target", ".tools", "src", "tests")
        shutil.copytree(handbook / "reference/exampleservice", self.package, ignore=ignored)

    def replace(self, name: str, old: str, new: str) -> None:
        file = self.package / name
        text = file.read_text()
        self.assertIn(old, text)
        file.write_text(text.replace(old, new, 1))

    def test_accepts_the_committed_package(self) -> None:
        verify_makefile(self.package, "rust")
        verify_rust(self.templates, self.package)

    def test_rejects_policy_that_differs_from_the_template(self) -> None:
        for name, old, new in [
            ("Cargo.toml", 'unsafe_code = "forbid"', 'unsafe_code = "warn"'),
            ("clippy.toml", "too-many-lines-threshold = 60", "too-many-lines-threshold = 600"),
            ("rust-toolchain.toml", 'channel = "', 'channel = "1.0.0" # "'),
            ("crates/core/clippy.toml", "jiff::Timestamp::now", "jiff::Timestamp::then"),
            ("crates/core/Cargo.toml", "[lints]\nworkspace = true", "[lints]\nworkspace = false"),
            ("Dockerfile", "FROM rust:", "FROM rust:0"),
        ]:
            with self.subTest(name=name):
                original = (self.package / name).read_text()
                self.replace(name, old, new)
                with self.assertRaises(ValueError):
                    verify_rust(self.templates, self.package)
                (self.package / name).write_text(original)

    def test_rejects_a_gate_that_skips_a_stage_or_allows_warnings(self) -> None:
        for old, new in [
            (
                "verify: lock-check fmt-check lint test doc deny",
                "verify: lock-check fmt-check test doc deny",
            ),
            ("CARGO_BUILD_WARNINGS := deny", "CARGO_BUILD_WARNINGS := warn"),
        ]:
            with self.subTest(change=new):
                original = (self.package / "Makefile").read_text()
                self.replace("Makefile", old, new)
                with self.assertRaises(ValueError):
                    verify_makefile(self.package, "rust")
                (self.package / "Makefile").write_text(original)
