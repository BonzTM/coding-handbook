"""Repeat the unit tests of the references, to find tests that fail only sometimes."""

import logging
import os
import re
import shlex
import subprocess
from collections import Counter
from collections.abc import Iterable
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
from pathlib import Path
from tempfile import TemporaryDirectory

from checks.commands import run
from checks.languages import Language, UnitTests
from checks.parts import PARALLEL

TIMEOUT_SECONDS = 300


@dataclass(frozen=True)
class Outcome:
    failed: set[str]
    log: str


def failed_tests(tests: UnitTests, code: int, log: str) -> set[str]:
    if not code:
        return set()
    return set(re.findall(tests.failed, log, re.MULTILINE)) or {f"exit code {code} without a test"}


def run_once(folder: Path, tests: UnitTests) -> Outcome:
    """Run the suite once. Its own temporary folder keeps parallel runs apart."""
    with TemporaryDirectory() as scratch:
        try:
            done = subprocess.run(  # noqa: S603 -- fixed commands from checks/languages.py
                shlex.split(tests.command),
                cwd=folder,
                env=os.environ | {"GOWORK": "off", "NO_COLOR": "1", "TMPDIR": scratch},
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                check=False,
                timeout=TIMEOUT_SECONDS,
            )
        except subprocess.TimeoutExpired as error:
            log = (error.output or b"").decode(errors="replace")
            return Outcome({f"no end after {TIMEOUT_SECONDS} s"}, log)
    log = done.stdout.decode(errors="replace")
    return Outcome(failed_tests(tests, done.returncode, log), log)


def repeat_tests(folders: Iterable[Path], tests: UnitTests, count: int) -> list[str]:
    """Return each test that failed at least once. Print the log of its first failure."""
    failures: Counter[str] = Counter()
    with ThreadPoolExecutor(PARALLEL) as pool:
        runs = {pool.submit(run_once, folder, tests): folder for folder in [*folders] * count}
        for future in as_completed(runs):
            outcome = future.result()
            names = {f"{runs[future].name}: {test}" for test in outcome.failed}
            if names - failures.keys():
                logging.info("\n=== %s\n%s", ", ".join(sorted(names)), outcome.log)
            failures.update(names)
    return [f"{name} failed in {times} of {count} runs" for name, times in failures.most_common()]


def repeat_language(folders: list[Path], language: Language, count: int) -> list[str]:
    if language.tests is None:
        raise ValueError("the language names no unit tests")
    for folder in folders:
        for command in (*language.install, *language.tests.prepare):
            run(folder, command)
    logging.info("Running the unit tests of each reference %d times", count)
    return repeat_tests(folders, language.tests, count)
