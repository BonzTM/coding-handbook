"""Exercise both sides of the repeated unit tests."""

import subprocess
import sys
from dataclasses import replace
from pathlib import Path
from unittest.mock import patch

from checks.handbook import check_language
from checks.languages import LANGUAGES, Language, UnitTests
from checks.repeat import repeat_language, repeat_tests
from checks.test_checks import Scratch

ROOT = Path(__file__).resolve().parents[1]
# Each run takes the next number. With `set -C` the shell creates a file for one process only.
# Do not use mkdir: in uutils coreutils (Ubuntu 26.04) it can succeed for two processes.
SUITE = """n=1
until (set -C; : > "run-$n") 2>/dev/null; do n=$((n + 1)); done
echo "suite log of run $n"
"""
TESTS = UnitTests("sh suite.sh", r"^FAIL (\S+)", prepare=("test -e suite.sh",))


class RepeatTests(Scratch):
    def repeat(self, script: str, count: int = 4) -> tuple[list[str], str]:
        self.write("shop/suite.sh", SUITE + script)
        with self.assertLogs(level="INFO") as logs:
            language = Language("make verify", {}, tests=TESTS)
            failures = repeat_language([self.root / "shop"], language, count)
        self.assertEqual(len(list(self.root.glob("shop/run-*"))), count)
        return failures, "\n".join(logs.output)

    def test_a_reliable_suite_passes(self) -> None:
        self.assertEqual(self.repeat("echo FAIL is only a word here")[0], [])

    def test_one_failure_in_many_runs_is_reported_with_its_log(self) -> None:
        failures, logs = self.repeat('[ "$n" != 3 ] || { echo "FAIL test_race"; exit 1; }')
        self.assertEqual(failures, ["shop: test_race failed in 1 of 4 runs"])
        self.assertIn("suite log of run 3", logs)
        self.assertNotIn("suite log of run 1", logs)

    def test_a_failure_without_a_test_name_is_reported(self) -> None:
        failures, _ = self.repeat("exit 9")
        self.assertEqual(failures, ["shop: exit code 9 without a test failed in 4 of 4 runs"])

    def test_a_run_that_does_not_end_is_reported(self) -> None:
        self.write("shop/suite.sh", "echo started; exec sleep 60\n")
        with patch("checks.repeat.TIMEOUT_SECONDS", 0.2), self.assertLogs(level="INFO") as logs:
            failures = repeat_tests([self.root / "shop"], TESTS, 1)
        self.assertEqual(failures, ["shop: no end after 0.2 s failed in 1 of 1 runs"])
        self.assertIn("started", "\n".join(logs.output))

    def test_every_language_must_name_its_unit_tests(self) -> None:
        language = LANGUAGES["golang"]
        finding = "golang names no unit tests for --repeat"
        self.assertNotIn(finding, check_language(ROOT / "golang", language))
        self.assertIn(finding, check_language(ROOT / "golang", replace(language, tests=None)))
        with self.assertRaisesRegex(ValueError, "names no unit tests"):
            repeat_language([], replace(language, tests=None), 1)

    def test_the_option_needs_a_language_and_a_positive_number(self) -> None:
        for arguments in (["docs", "--repeat", "2"], ["golang", "--repeat", "0"]):
            command = [sys.executable, "-B", str(ROOT / "verify"), *arguments]
            done = subprocess.run(command, capture_output=True, check=False)  # noqa: S603 -- this repository's own script
            self.assertEqual(done.returncode, 2)
