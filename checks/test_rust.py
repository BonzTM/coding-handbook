"""Exercise both sides of the Rust policy comparison and of the command environment."""

import os
import shutil
from pathlib import Path
from unittest.mock import patch

from checks.commands import run
from checks.gates import check_gate
from checks.languages import RUST, Language
from checks.rust import compare_policy
from checks.test_checks import Scratch

RUST_HANDBOOK = Path(__file__).resolve().parents[1] / "rust"


class PolicyTests(Scratch):
    def setUp(self) -> None:
        super().setUp()
        self.templates, self.package = self.root / "templates", self.root / "exampleservice"
        shutil.copytree(RUST_HANDBOOK / "templates", self.templates)
        ignored = shutil.ignore_patterns("target", ".tools", "src", "tests")
        shutil.copytree(RUST_HANDBOOK / "reference/exampleservice", self.package, ignore=ignored)

    def problems(self) -> list[str]:
        return [*compare_policy(self.templates, self.package), *check_gate(self.package, RUST)]

    def test_accepts_the_committed_package(self) -> None:
        self.assertEqual(self.problems(), [])

    def test_rejects_a_weaker_policy(self) -> None:
        for name, old, new, expected in (
            ("Cargo.toml", 'unsafe_code = "forbid"', 'unsafe_code = "warn"', "lints differ"),
            ("crates/core/clippy.toml", "Timestamp::now", "Timestamp::then", "clippy.toml differs"),
            ("crates/core/Cargo.toml", "[lints]\nworkspace = true", "", "does not inherit"),
            ("Makefile", "WARNINGS := deny", "WARNINGS := warn", "does not deny warnings"),
            (
                "Makefile",
                "verify: lock-check fmt-check",
                "verify: fmt-check",
                "missing or reordered",
            ),
        ):
            with self.subTest(expected=expected):
                file = self.package / name
                text = file.read_text(encoding="utf-8")
                self.assertIn(old, text)
                file.write_text(text.replace(old, new, 1), encoding="utf-8")
                self.assertIn(expected, "\n".join(self.problems()))
                file.write_text(text, encoding="utf-8")


class EnvironmentTests(Scratch):
    def test_defaults_name_the_domain_and_yield_to_the_caller(self) -> None:
        language = Language("make verify", {}, defaults={"PROBE_DIR": "{domain}/shared"})
        defaults = language.environment(self.root)
        self.assertEqual(defaults, {"PROBE_DIR": f"{self.root}/shared"})
        self.write("Makefile", 'expect:\n\ttest "$$PROBE_DIR" = "$(WANT)"\n')
        run(self.root, f"make expect WANT={self.root}/shared", defaults=defaults)
        with patch.dict(os.environ, {"PROBE_DIR": "/elsewhere"}):
            run(self.root, "make expect WANT=/elsewhere", defaults=defaults)
