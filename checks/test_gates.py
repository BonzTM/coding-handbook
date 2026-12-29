"""Exercise both sides of the gate, copy and pin rules."""

import json
import os
import subprocess
from pathlib import Path

from checks.gates import check_copies, check_gate, check_mirrors, check_pins, check_repeats
from checks.handbook import projects
from checks.languages import CSHARP, GO, GODOT, TYPESCRIPT, Language, Repeats
from checks.test_checks import Scratch

MAKE = Language(gate="make verify", stages={"lint": r"linter run", "test": r"runner test"})
MAKEFILE = "verify: lint extra test ## gate\n\nlint:\n\tlinter run\n\nextra:\n\ttool\n\ntest:\n\trunner test\n"


class GateTests(Scratch):
    def problems(self, text: str) -> list[str]:
        self.write("Makefile", text)
        return [error.removeprefix(f"{self.root} ") for error in check_gate(self.root, MAKE)]

    def test_make_stages_must_do_their_work(self) -> None:
        self.assertEqual(self.problems(MAKEFILE), [])
        no_op = MAKEFILE.replace("\trunner test", "\t@true")
        self.assertIn("stage test does nothing", self.problems(no_op))
        self.assertEqual(
            self.problems(MAKEFILE.replace("\ttool", '\t@echo "done"')),
            ["stage extra does nothing"],
        )
        for hidden in ("-linter run", "@-linter run", "linter run || true", "linter run; exit 0"):
            with self.subTest(hidden=hidden):
                text = MAKEFILE.replace("\tlinter run", f"\t{hidden}")
                self.assertEqual(self.problems(text), ["stage lint hides a failure"])

    def test_make_stages_must_be_present_and_ordered(self) -> None:
        for order in ("test lint", "lint # test", "lint"):
            with self.subTest(order=order):
                text = MAKEFILE.replace("lint extra test ##", f"{order} ##")
                self.assertIn("missing or reordered", self.problems(text)[0])

    def test_npm_stages_must_do_their_work(self) -> None:
        template = Path(__file__).resolve().parents[1] / "typescript/templates/package.json.txt"
        manifest = json.loads(template.read_text(encoding="utf-8"))
        self.write("package.json", json.dumps(manifest))
        self.assertEqual(check_gate(self.root, TYPESCRIPT), [])
        manifest["scripts"]["audit"] = "npm audit || true"
        self.write("package.json", json.dumps(manifest))
        self.assertIn("audit hides a failure", check_gate(self.root, TYPESCRIPT)[0])
        manifest["scripts"]["verify"] = "true"
        self.write("package.json", json.dumps(manifest))
        self.assertIn("missing or reordered", check_gate(self.root, TYPESCRIPT)[0])

    def test_powershell_stages_must_check_exit_codes(self) -> None:
        template = Path(__file__).resolve().parents[1] / "csharp/templates/verify.ps1"
        script = template.read_text(encoding="utf-8")
        self.write("verify.ps1", script)
        self.assertEqual(check_gate(self.root, CSHARP), [])
        self.write("verify.ps1", script.replace("    Assert-LastExitCode 'restore'\n", ""))
        self.assertIn("restore hides a failure", check_gate(self.root, CSHARP)[0])
        self.write("verify.ps1", "exit 0\n")
        self.assertIn("missing or reordered", check_gate(self.root, CSHARP)[0])

    def test_bash_stages_must_do_their_work(self) -> None:
        template = Path(__file__).resolve().parents[1] / "godot" / GODOT.starter / "verify.sh"
        script = template.read_text(encoding="utf-8")
        self.write("verify.sh", script)
        self.assertEqual(check_gate(self.root, GODOT), [])
        self.write("verify.sh", script.replace("xargs -0 gdlint", "xargs -0 gdlint || true"))
        self.assertIn("lint hides a failure", check_gate(self.root, GODOT)[0])
        self.write("verify.sh", script.replace("import scripts balance", "import balance"))
        self.assertIn("missing or reordered", check_gate(self.root, GODOT)[0])

    def test_go_must_prove_generated_code_and_import_rules(self) -> None:
        template = Path(__file__).resolve().parents[1] / "golang/templates/Makefile"
        text = template.read_text(encoding="utf-8")
        for old, new, expected in (
            ("lint boundary-check vet", "lint vet", "missing or reordered"),
            ("--enable-only depguard", "", "boundary-check does not run"),
            ('commit the new files in $(GENERATED)"; exit 1', '"', "gen-check does not run"),
        ):
            with self.subTest(expected=expected):
                self.assertIn(old, text)
                self.write("Makefile", text.replace(old, new))
                self.assertIn(expected, check_gate(self.root, GO)[0])


class CopyTests(Scratch):
    def test_detects_divergent_copy(self) -> None:
        self.write("templates/gate", "check")
        self.write("reference/gate", "check")
        folders = self.root / "templates", self.root / "reference"
        self.assertEqual(check_copies(*folders, ("gate",)), [])
        self.write("reference/gate", "skip")
        self.assertIn("differs", check_copies(*folders, ("gate",))[0])

    def test_repeated_code_may_differ_only_in_the_project_name(self) -> None:
        repeats = Repeats(("internal/log/*.go",), "example.com/{reference}")
        folders = [self.root / name for name in ("shop", "bank")]
        for folder in folders:
            self.write(f"{folder.name}/internal/log/log.go", f"import example.com/{folder.name}\n")
        self.write("shop/internal/log/audit.go", "only the shop audits\n")
        self.write("bank/internal/log/probe/probe.go", "outside the glob\n")
        self.assertEqual(check_repeats(folders, repeats), [])
        self.write("bank/internal/log/log.go", "import example.com/bank\n// changed\n")
        found = check_repeats(folders, repeats)
        self.assertEqual(
            found, [f"{self.root}/bank/internal/log/log.go differs from the copy in shop"]
        )
        only_shop = Repeats(repeats.globs, repeats.own_name, references=("shop",))
        self.assertEqual(check_repeats(folders, only_shop), [])
        absent = Repeats(("internal/auth/*.go",))
        self.assertIn("has no file for", check_repeats(folders, absent)[0])

    def test_a_filled_template_must_match_the_service(self) -> None:
        language = Language("make verify", {}, values={"<app>": "shop"}, mirrors=("lint.yml",))
        self.write("templates/lint.yml", "module: <app>\n")
        self.write("service/lint.yml", "module: shop\n")
        folders = self.root / "templates", self.root / "service"
        self.assertEqual(check_mirrors(*folders, language), [])
        self.write("templates/lint.yml", "")
        self.assertIn("differs", check_mirrors(*folders, language)[0])

    def test_shared_dependencies_need_one_version(self) -> None:
        manifest = TYPESCRIPT.manifest
        assert manifest  # noqa: S101 -- narrows the optional registry field
        self.write("package.json.txt", '{"zod": "4.6.7", "pg": "8.0.0"}')
        self.write("package.json", '{"zod": "4.6.7", "react": "19.0.0"}')
        self.assertEqual(check_pins(self.root, self.root, manifest), [])
        self.write("package.json", '{"zod": "4.5.0"}')
        self.assertIn("pins zod 4.5.0", check_pins(self.root, self.root, manifest)[0])


class FormatterTests(Scratch):
    def test_go_formatting_rejects_diff_and_tool_failure(self) -> None:
        tool = self.write(
            "go",
            '#!/bin/sh\ncase "$*" in *"golangci-lint fmt --diff") ;; *) exit 99 ;; esac\n'
            'case "$PROBE" in diff) echo patch ;; error) echo failure >&2; exit 2 ;; esac\n',
        )
        tool.chmod(0o700)
        domain = Path(__file__).resolve().parents[1] / "golang"
        for folder in [domain / "templates", *projects(domain)]:
            self.assertEqual(check_gate(folder, GO), [])
            for case in ("clean", "diff", "error"):
                with self.subTest(folder=folder, case=case):
                    result = subprocess.run(
                        ["make", "fmt-check"],  # noqa: S607 -- controlled PATH contains only the stub and OS defaults
                        cwd=folder,
                        capture_output=True,
                        env={"PATH": f"{self.root}{os.pathsep}{os.defpath}", "PROBE": case},
                        check=False,
                        timeout=10,
                    )
                    self.assertEqual(result.returncode == 0, case == "clean", result.stderr)
