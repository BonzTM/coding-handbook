"""Create a project of each shape that a generator offers, and run the gate of each one."""

import logging
import os
import re
import shlex
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

from checks.languages import Generator, Language

PARALLEL = 2
SHOWN = 3000


def capture(folder: Path, command: str) -> str:
    """Run one fixed command. Return the end of its output when it fails."""
    result = subprocess.run(  # noqa: S603 -- fixed commands from checks/languages.py
        shlex.split(command),
        cwd=folder,
        env=os.environ | {"GOWORK": "off"},
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        timeout=1800,
        check=False,
    )
    return f"{command} failed\n{result.stdout[-SHOWN:]}" if result.returncode else ""


def create_and_verify(source: Path, generator: Generator, gate: str, shape: str) -> str:
    with TemporaryDirectory() as scratch:
        project = Path(scratch).resolve() / f"orders-{shape}"
        create = generator.command.format(source=source, shape=shape, project=project)
        failure = capture(source.parent, create) or capture(project, gate)
    logging.info("%s: new %s project", "rejected" if failure else "accepted", shape)
    return failure and f"new {shape} project: {failure}"


def check_new_projects(domain: Path, language: Language) -> None:
    generator = language.generator
    if generator is None:
        return
    source = domain / generator.source
    shapes = re.findall(generator.shape, source.read_text(encoding="utf-8"))
    if not shapes:
        raise ValueError(f"{source} offers no shape")
    with ThreadPoolExecutor(PARALLEL) as pool:
        results = pool.map(
            lambda shape: create_and_verify(source, generator, language.gate, shape), shapes
        )
        failures = [failure for failure in results if failure]
    if failures:
        raise ValueError("\n".join(failures))
