"""Exercise both sides of the parallel run, of a real part, and of the identity copies."""

import subprocess
import sys
from pathlib import Path
from threading import Barrier
from unittest.mock import patch

from checks.identity import check_identity
from checks.parts import PARALLEL, Part, Result, run_languages, run_part
from checks.test_checks import Scratch

ROOT = Path(__file__).resolve().parents[1]


class PartTests(Scratch):
    def run_with(self, codes: dict[str, int]) -> tuple[list[str], list[str]]:
        started: list[str] = []

        def work(part: Part) -> Result:
            started.append(str(part))
            return Result(part, codes.get(str(part), 0), f"log of {part}\n", 0)

        first = [Part("go", "package/a"), Part("go", "package/b"), Part("rust", "package/a")]
        after = [Part("go", "fixtures"), Part("rust", "fixtures")]
        with self.assertLogs(level="INFO") as logs:
            failures = run_languages(first, after, work)
        self.assertIn("log of go package/b", "\n".join(logs.output))
        return failures, started

    def test_every_part_must_pass(self) -> None:
        failures, started = self.run_with({})
        self.assertEqual((failures, len(started)), ([], 5))
        failures, _ = self.run_with({"rust fixtures": 1})
        self.assertEqual(failures, ["rust fixtures failed"])

    def test_a_failed_package_stops_only_its_language(self) -> None:
        failures, started = self.run_with({"go package/b": 2})
        self.assertIn("go package/b failed", failures)
        self.assertIn("go fixtures did not run, because a package failed", failures)
        self.assertNotIn("go fixtures", started)
        self.assertIn("rust fixtures", started)

    def test_parts_run_at_the_same_time(self) -> None:
        together = Barrier(PARALLEL, timeout=10)

        def work(part: Part) -> Result:
            together.wait()
            return Result(part, 0, "", 0)

        with self.assertLogs(level="INFO"):
            parts = [Part("go", str(number)) for number in range(PARALLEL)]
            self.assertEqual(run_languages(parts, [], work), [])

    def test_a_part_is_a_process_with_its_own_temporary_folder(self) -> None:
        script = 'import os, sys\nprint(os.environ["TMPDIR"], sys.argv[1:])\nsys.exit({})\n'
        for code in (0, 7):
            self.write("verify", script.format(code))
            with self.assertLogs(level="INFO"):
                result = run_part(self.root, Part("go", "package/a"))
            self.assertEqual(result.code, code)
            self.assertIn("['go', '--part', 'package/a']", result.output)
            self.assertFalse(Path(result.output.split()[0]).exists())

    def test_parts_share_the_lock_folder_of_nuget(self) -> None:
        self.write(
            "verify", 'import os\nprint(os.environ["TMPDIR"], os.environ["NUGET_SCRATCH"])\n'
        )
        for given in ("", "/given/scratch"):
            with (
                self.subTest(given=given),
                patch.dict("os.environ", {"NUGET_SCRATCH": given}),
                self.assertLogs(level="INFO"),
            ):
                runs = [run_part(self.root, Part("c#", name)).output.split() for name in "ab"]
                self.assertNotEqual(runs[0][0], runs[1][0])
                self.assertEqual(runs[0][1], runs[1][1])
                self.assertFalse(runs[0][1].startswith(runs[0][0]))
                self.assertEqual(runs[0][1], given or runs[0][1])

    def test_an_unknown_part_is_a_failure(self) -> None:
        command = [sys.executable, "-B", str(ROOT / "verify"), "golang", "--part", "package/absent"]
        done = subprocess.run(command, capture_output=True, text=True, check=False)  # noqa: S603 -- this repository's own script
        self.assertEqual(done.returncode, 1)
        self.assertIn("golang has no part package/absent", done.stderr)


class IdentityTests(Scratch):
    def setUp(self) -> None:
        super().setUp()
        self.own = "platform/local-identity"
        self.copy = "go/reference/shop/local-identity"
        self.write(f"{self.own}/README.md", "guide\n")
        self.write(f"{self.own}/compose.yaml", "# See README.md.\nimage: idp\n")
        self.write(f"{self.own}/get_token.py", 'AUDIENCE = "orders"\n')
        self.write(f"{self.copy}/compose.yaml", "# Local only.\nimage: idp\n")
        self.write(f"{self.copy}/get_token.py", 'AUDIENCE = "widgets"\n')

    def problems(self) -> list[str]:
        files = {file for file in self.root.rglob("*") if file.is_file()}
        return check_identity(self.root, files)

    def test_a_copy_may_change_the_resource_and_handbook_links(self) -> None:
        self.assertEqual(self.problems(), [])

    def test_any_other_difference_is_a_failure(self) -> None:
        for name, text, expected in (
            ("compose.yaml", "# Local only.\nimage: other\n", "compose.yaml differs"),
            ("compose.yaml", "# Local only.\nimage: idp\nextra: 1\n", "compose.yaml differs"),
            ("get_token.py", "print()\n", "states no AUDIENCE"),
            ("users.json", "{}\n", "users.json is not in"),
        ):
            with self.subTest(expected=expected):
                file = self.root / self.copy / name
                before = file.read_text(encoding="utf-8") if file.is_file() else None
                file.write_text(text, encoding="utf-8")
                self.assertIn(expected, "\n".join(self.problems()))
                file.unlink() if before is None else file.write_text(before, encoding="utf-8")
        (self.root / self.copy / "compose.yaml").unlink()
        self.assertIn("has no compose.yaml", self.problems()[0])
