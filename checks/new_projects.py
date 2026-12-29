"""Create a project of each shape that a generator offers, and run the gate of each one."""

import re
from pathlib import Path
from tempfile import TemporaryDirectory

from checks.commands import run
from checks.languages import Language


def shapes(domain: Path, language: Language) -> list[str]:
    generator = language.generator
    if generator is None:
        return []
    source = domain / generator.source
    found = re.findall(generator.shape, source.read_text(encoding="utf-8"))
    if not found:
        raise ValueError(f"{source} offers no shape")
    return found


def check_new_project(domain: Path, language: Language, shape: str) -> None:
    generator = language.generator
    if generator is None or shape not in shapes(domain, language):
        raise ValueError(f"{domain.name} creates no {shape} project")
    source = domain / generator.source
    with TemporaryDirectory() as scratch:
        project = Path(scratch).resolve() / f"orders-{shape}"
        run(source.parent, generator.command.format(source=source, shape=shape, project=project))
        if install := generator.install.get(shape, generator.install.get("*", "")):
            run(project, install)
        run(project, language.gate)
