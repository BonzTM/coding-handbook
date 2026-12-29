"""Run independent parts of the language gates at the same time.

Each part is a new `./verify` process, so its output stays together. Each one has its own
temporary folder, because tools such as golangci-lint keep a global lock there. NuGet is the
exception: its locks protect the package cache that all parts share.
"""

import getpass
import logging
import os
import subprocess
import sys
import time
from collections.abc import Callable, Iterable
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
from pathlib import Path
from tempfile import TemporaryDirectory, gettempdir

PARALLEL = 3


@dataclass(frozen=True)
class Part:
    language: str
    name: str

    def __str__(self) -> str:
        return f"{self.language} {self.name}"


@dataclass(frozen=True)
class Result:
    part: Part
    code: int
    output: str
    seconds: float


def nuget_scratch() -> str:
    """Return the one lock folder of NuGet. The default is the folder that NuGet uses on Linux."""
    default = Path(gettempdir()) / f"NuGetScratch{getpass.getuser()}"
    return os.environ.get("NUGET_SCRATCH") or str(default)


def run_part(root: Path, part: Part) -> Result:
    logging.info("start %s", part)
    started = time.monotonic()
    command = [sys.executable, "-B", str(root / "verify"), part.language, "--part", part.name]
    with TemporaryDirectory() as scratch:
        done = subprocess.run(  # noqa: S603 -- this script with names from the registry
            command,
            cwd=root,
            env=os.environ | {"TMPDIR": scratch, "NUGET_SCRATCH": nuget_scratch()},
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            check=False,
        )
    output = done.stdout.decode(errors="replace")
    return Result(part, done.returncode, output, time.monotonic() - started)


def run_parts(parts: Iterable[Part], work: Callable[[Part], Result]) -> set[Part]:
    """Print the log of each part when it ends. Return the parts that failed."""
    failed: set[Part] = set()
    with ThreadPoolExecutor(PARALLEL) as pool:
        for future in as_completed([pool.submit(work, part) for part in parts]):
            result = future.result()
            state = f"failed with exit code {result.code}" if result.code else "passed"
            title = f"{result.part} {state} in {result.seconds:.0f} s"
            logging.info("\n=== %s\n%s=== end of %s", title, result.output, title)
            if result.code:
                failed.add(result.part)
    return failed


def run_languages(
    packages: list[Part], followers: list[Part], work: Callable[[Part], Result]
) -> list[str]:
    """Run the packages. Then run what follows them in each language that passed."""
    failed = run_parts(packages, work)
    broken = {part.language for part in failed}
    ready = [part for part in followers if part.language not in broken]
    failed |= run_parts(ready, work)
    skipped = [part for part in followers if part.language in broken]
    return [
        *(f"{part} failed" for part in sorted(failed, key=str)),
        *(f"{part} did not run, because a package failed" for part in skipped),
    ]
