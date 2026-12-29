"""Turn the templates into a project and run its gate.

The reference service supplies the code that a new project writes for itself. The
templates replace its tool files, and then its entrypoint.
"""

import re
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from checks.commands import run
from checks.languages import Language

INDEX_ROW = re.compile(r"^\| \[[^\]]+\]\(([^)]+)\) \| `([^`]+)`", re.MULTILINE)
SOURCE_ROOTS = ("src/", "cmd/", "crates/")
BUILD_OUTPUT = shutil.ignore_patterns(
    ".venv", "node_modules", "bin", "obj", "dist", "target", ".tools", "coverage*", "artifacts"
)


def fill(text: str, language: Language) -> str:
    for placeholder, value in language.values.items():
        text = text.replace(placeholder, value)
    return text


def destinations(templates: Path, language: Language) -> dict[Path, str]:
    """Read where each template goes from the Template Index. Numbered records are optional."""
    index = (templates / "README.md").read_text(encoding="utf-8")
    return {
        templates / name: fill(target, language)
        for name, target in INDEX_ROW.findall(index)
        if "NNNN" not in target
    }


def is_source(target: str) -> bool:
    return target.startswith(SOURCE_ROOTS)


def install(templates: Path, project: Path, language: Language, *, source: bool) -> list[str]:
    installed = []
    for template, target in destinations(templates, language).items():
        if is_source(target) != source:
            continue
        file = project / target
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(fill(template.read_text(encoding="utf-8"), language), encoding="utf-8")
        installed.append(target)
    return installed


def attempt(project: Path, commands: tuple[str, ...], label: str) -> str:
    try:
        for command in commands:
            run(project, command, label)
    except (OSError, subprocess.SubprocessError) as error:
        return f"{label}: {error}"
    return ""


def check_templates(domain: Path, language: Language) -> None:
    templates = domain / "templates"
    with TemporaryDirectory() as scratch:
        project = Path(scratch).resolve() / "exampleservice"
        shutil.copytree(domain / "reference/exampleservice", project, ignore=BUILD_OUTPUT)
        run(project, "git init --quiet")
        tools = install(templates, project, language, source=False)
        gate = (*language.relock, *language.install, language.gate)
        errors = [attempt(project, gate, f"{domain.name} tool templates")]
        if source := install(templates, project, language, source=True):
            label = f"{domain.name} source templates"
            build = tuple(c.replace("{sources}", " ".join(source)) for c in language.compile)
            errors.append(attempt(project, (*language.relock, *build), label))
        if not tools or not source:
            errors.append(f"{domain.name}: the Template Index lists no tool or source template")
    if failures := [error for error in errors if error]:
        raise ValueError("\n".join(failures))
