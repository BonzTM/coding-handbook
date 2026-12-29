"""Check that each gate runs its stages and cannot hide a failure."""

import json
import re
from pathlib import Path

from checks.languages import Language, Manifest, Repeats

Gate = tuple[list[str], dict[str, str]]

HIDDEN_FAILURE = re.compile(
    r"^\t@?-|\|\|\s*(?:true|:)(?:\s|$)|;\s*(?:true|exit 0)\s*$", re.MULTILINE
)
NO_WORK = re.compile(r"^\s*(?:@?(?:true|:|exit 0|echo\b.*|#.*)\s*)?$")


def read_make(folder: Path) -> Gate:
    text = (folder / "Makefile").read_text(encoding="utf-8")
    target = re.search(r"^verify:([^#\n]*)", text, re.MULTILINE)
    recipes = re.findall(r"^([\w-]+):(?!=)[^\n]*\n((?:\t[^\n]*\n?)*)", text, re.MULTILINE)
    return (target[1].split() if target else []), dict(recipes)


def read_npm(folder: Path) -> Gate:
    source = folder / "package.json"
    if not source.is_file():
        source = folder / "package.json.txt"
    scripts: dict[str, str] = json.loads(source.read_text(encoding="utf-8"))["scripts"]
    steps = scripts.get("verify", "").split(" && ")
    return [re.sub(r"^npm (?:run )?", "", step) for step in steps], scripts


def read_powershell(folder: Path) -> Gate:
    text = (folder / "verify.ps1").read_text(encoding="utf-8")
    plan = re.search(r"'all'\s*\{ @\(([^)]*)\)", text)
    functions = re.findall(
        r"^function Invoke-(\w+)Stage \{\n(.*?)^\}", text, re.MULTILINE | re.DOTALL
    )
    return re.findall(r"'(\w+)'", plan[1] if plan else ""), {
        name.lower(): body for name, body in functions
    }


def read_bash(folder: Path) -> Gate:
    text = (folder / "verify.sh").read_text(encoding="utf-8")
    plan = re.search(r"^STAGES=\(([^)]*)\)", text, re.MULTILINE)
    functions = re.findall(r"^stage_(\w+)\(\) \{\n(.*?)^\}", text, re.MULTILINE | re.DOTALL)
    return (plan[1].split() if plan else []), dict(functions)


READERS = {
    "make": read_make,
    "npm": read_npm,
    "pwsh": read_powershell,
    "./verify.sh": read_bash,
}


def unchecked_commands(body: str) -> bool:
    """PowerShell continues after a native failure unless the script asserts the exit code."""
    calls = re.split(r"^(?! *Assert)[^\n#]*\bdotnet \w", body, flags=re.MULTILINE)[1:]
    return any("Assert-LastExitCode" not in call for call in calls)


def check_gate(folder: Path, language: Language) -> list[str]:
    kind = language.gate.split()[0]
    order, bodies = READERS[kind](folder)
    required = list(language.stages)
    if [stage for stage in order if stage in required] != required:
        return [f"{folder} missing or reordered verify stages: expected {' '.join(required)}"]
    errors: list[str] = []
    for stage in order:
        body = bodies.get(stage, "")
        if not re.search(language.stages.get(stage, ""), body):
            errors.append(f"{folder} stage {stage} does not run {language.stages[stage]}")
        if all(NO_WORK.match(line) for line in body.splitlines()):
            errors.append(f"{folder} stage {stage} does nothing")
        if HIDDEN_FAILURE.search(body) or (kind == "pwsh" and unchecked_commands(body)):
            errors.append(f"{folder} stage {stage} hides a failure")
    return errors


def pins(source: Path, pattern: str) -> dict[str, str]:
    return dict(re.findall(pattern, source.read_text(encoding="utf-8")))


def check_pins(templates: Path, folder: Path, manifest: Manifest) -> list[str]:
    starter = pins(templates / manifest.template, manifest.pin)
    actual = pins(folder / manifest.reference, manifest.pin)
    return [
        f"{folder} pins {name} {actual[name]}, but the template pins {starter[name]}"
        for name in sorted(starter.keys() & actual.keys())
        if starter[name] != actual[name]
    ]


def check_copies(templates: Path, folder: Path, names: tuple[str, ...]) -> list[str]:
    return [
        f"{folder / name} differs from the template"
        for name in names
        if (folder / name).is_file()
        and (folder / name).read_bytes() != (templates / name).read_bytes()
    ]


def check_mirrors(templates: Path, service: Path, language: Language) -> list[str]:
    return [
        f"{service / name} differs from the filled template"
        for name in language.mirrors
        if language.fill((templates / name).read_text(encoding="utf-8"))
        != (service / name).read_text(encoding="utf-8")
    ]


def check_repeats(references: list[Path], repeats: Repeats) -> list[str]:
    """Compare each repeated file with the first reference that holds it."""
    folders = [f for f in references if not repeats.references or f.name in repeats.references]
    first: dict[str, tuple[Path, str]] = {}
    errors: list[str] = []
    for folder in folders:
        own_name = repeats.own_name.replace("{reference}", folder.name)
        for file in sorted(file for glob in repeats.globs for file in folder.glob(glob)):
            name = file.relative_to(folder).as_posix()
            text = file.read_text(encoding="utf-8")
            text = text.replace(own_name, "{name}") if own_name else text
            owner, expected = first.setdefault(name, (folder, text))
            if text != expected:
                errors.append(f"{file} differs from the copy in {owner.name}")
    unused = [
        glob
        for glob in repeats.globs
        if not any(True for folder in folders for _ in folder.glob(glob))
    ]
    return [*errors, *(f"{references[0].parent} has no file for {glob}" for glob in unused)]
