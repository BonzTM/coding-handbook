"""Validate local handbook contracts. No network or third-party modules."""

import json
import logging
import re
import subprocess
from collections.abc import Iterable
from pathlib import Path

from checks.budget import SHOWN, check_budget, measure
from checks.gates import check_copies, check_gate, check_mirrors, check_pins, check_repeats
from checks.identity import check_identity
from checks.languages import LANGUAGES, Language
from checks.links import check_links, prose
from checks.versions import check_versions
from checks.workflows import (
    check_ci_gate,
    check_database_probes,
    check_matrix,
    check_required_job,
    check_workflow,
    workflows,
)

DOMAINS = {*LANGUAGES, "game-design", "platform"}
SUPPORT_FOLDERS = {"checks"}
PLATFORM_INDEXES = ("decisions", "fixtures")
FIXTURE_COPIES = "platform-fixtures"
SERVICE = "reference/exampleservice"
ROUTES = "| Change Type | Start Here | Also Update | Verify Or Confirm |"


def projects(domain: Path) -> list[Path]:
    folders = sorted(
        p for p in (domain / "reference").iterdir() if p.is_dir() and not p.name.startswith(".")
    )
    if not folders:
        raise ValueError(f"No reference packages under {domain}")
    return folders


def suite_packages(domain: Path, language: Language) -> list[Path]:
    """Find the reference packages that contain integration tests."""
    suite = language.suite
    if suite is None:
        return []
    return [
        folder
        for folder in projects(domain)
        if any(suite.text in file.read_text(encoding="utf-8") for file in folder.glob(suite.glob))
    ]


def inventory(root: Path) -> set[Path]:
    output = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],  # noqa: S607 -- use the workstation Git installation
        cwd=root,
        timeout=20,
    )
    files = {root / entry for entry in output.decode().split("\0") if entry}
    if missing := sorted(p for p in files if not p.is_file()):
        raise ValueError(f"missing files: {missing}")
    return files


def unknown_documents(row: str, domain: Path) -> list[str]:
    """Find handbook documents that a row names in code style but that do not exist."""
    named = re.findall(r"`([\w-]+)/([\w./-]+\.md)`", row)
    return [
        f"{folder}/{name}"
        for folder, name in named
        if (domain / folder).is_dir() and not (domain / folder / name).is_file()
    ]


def check_routes(text: str, domain: Path | None = None) -> list[str]:
    section = text.partition("## Change Routing\n")[2].split("\n## ", 1)[0]
    rows = [line for line in section.splitlines() if line.startswith("|")]
    if not rows[2:] or rows[0] != ROUTES:
        return ["missing change routing table"]
    errors: list[str] = []
    for row in rows[2:]:
        cells = re.split(r"(?<!\\)\|", row.strip("|"))
        if len(cells) != len(ROUTES.strip("|").split("|")) or not all(map(str.strip, cells)):
            errors.append(f"invalid routing row {row}")
        if domain:
            errors.extend(f"route names missing {name}" for name in unknown_documents(row, domain))
    return errors


def check_indexes(domain: Path, files: set[Path]) -> list[str]:
    errors: list[str] = []
    expected = ("checklists", "recipes", "templates", "decisions")
    folders = PLATFORM_INDEXES if domain.name == "platform" else expected
    for folder in folders:
        index = domain / folder / "README.md"
        content = prose(index)
        children = sorted(p for p in files if p.parent == index.parent and p != index)
        errors.extend(
            f"{index} does not list {file.name}" for file in children if file.name not in content
        )
    return errors


def check_fixtures(root: Path, files: set[Path]) -> list[str]:
    originals = root / "platform/fixtures"
    errors: list[str] = []
    for copy in sorted(file for file in files if file.parent.name == FIXTURE_COPIES):
        original = originals / copy.name
        if not original.is_file():
            errors.append(f"{copy.relative_to(root)} has no platform fixture")
        elif copy.read_bytes() != original.read_bytes():
            errors.append(f"{copy.relative_to(root)} differs from the platform fixture")
    return errors


def check_domain(root: Path, domain: Path, files: set[Path]) -> list[str]:
    if domain / "AGENTS.md" not in files:
        return ["has no AGENTS.md"]
    errors = [
        f"{page} does not list it"
        for page, entry in (
            ("AGENTS.md", f"`{domain.name}/AGENTS.md`"),
            ("README.md", f"- `{domain.name}/`"),
        )
        if entry not in prose(root / page)
    ]
    errors.extend(check_routes(prose(domain / "AGENTS.md"), domain))
    return [*errors, *check_indexes(domain, files)]


def check_domains(root: Path, files: set[Path]) -> list[str]:
    folders = {
        p.parent for p in files if p.parent.parent == root and p.name in {"README.md", "AGENTS.md"}
    }
    folders |= {root / name for name in DOMAINS}
    return [
        f"{domain.name}: {error}"
        for domain in sorted(folders)
        if domain.name not in SUPPORT_FOLDERS
        for error in check_domain(root, domain, files)
    ]


def check_language(domain: Path, language: Language) -> list[str]:
    templates = domain / "templates"
    ci = (templates / "github-workflows-ci.yml").read_text(encoding="utf-8")
    errors = [
        f"{domain.name} CI template {error}"
        for error in check_ci_gate(ci, language.ci_gate or language.gate)
    ]
    if language.gate not in prose(domain / "AGENTS.md"):
        errors.append(f"{domain.name}/AGENTS.md does not document {language.gate}")
    errors.extend(check_gate(domain / language.starter, language))
    errors.extend(check_mirrors(templates, domain / SERVICE, language))
    if language.tests is None:
        errors.append(f"{domain.name} names no unit tests for --repeat")
    if language.repeats:
        errors.extend(check_repeats(projects(domain), language.repeats))
    for folder in projects(domain):
        errors.extend(check_gate(folder, language))
        errors.extend(check_copies(templates, folder, language.copies))
        if language.manifest:
            errors.extend(check_pins(templates, folder, language.manifest))
        if language.compare:
            errors.extend(language.compare(templates, folder))
    return errors


def check_workflows(root: Path, files: set[Path]) -> list[str]:
    errors = [
        f"{file.relative_to(root)} {error}"
        for file in workflows(root, files)
        for error in check_workflow(file.read_text(encoding="utf-8"))
    ]
    text = (root / ".github/workflows/verify.yml").read_text(encoding="utf-8")
    suites = [name for name, language in LANGUAGES.items() if suite_packages(root / name, language)]
    gate = "./verify ${{ matrix.language }}"
    problems = [
        *check_matrix(text, "references", gate, list(LANGUAGES)),
        *check_matrix(text, "integration", f"{gate} --integration", suites),
        *check_required_job(text),
    ]
    return [*errors, *(f"verify.yml {problem}" for problem in problems)]


def check_renovate(root: Path, languages: Iterable[str]) -> list[str]:
    """Each language needs a group, or its template and reference pins move separately."""
    rules = json.loads((root / "renovate.json").read_text(encoding="utf-8"))["packageRules"]
    grouped = {name for rule in rules for name in rule.get("matchFileNames", [])}
    return [
        f"renovate.json has no group for {name}/**"
        for name in languages
        if f"{name}/**" not in grouped
    ]


def check_budgets(root: Path) -> list[str]:
    rows = measure(root, sorted(root / name for name in DOMAINS))
    logging.info("Largest routes:\n%s", "\n".join(f"  {row}" for row in rows[:SHOWN]))
    return check_budget(rows)


def find_problems(root: Path) -> list[str]:
    """Return each finding. It starts with the path or the handbook that must change."""
    files = inventory(root)
    problems = [
        *check_links(root, files),
        *check_fixtures(root, files),
        *check_identity(root, files),
        *check_domains(root, files),
        *check_budgets(root),
        *check_workflows(root, files),
        *check_renovate(root, LANGUAGES),
        *check_versions(root, files),
        *check_database_probes(root, files),
    ]
    for name, language in LANGUAGES.items():
        problems.extend(check_language(root / name, language))
    pages = sum(p.suffix == ".md" for p in files)
    logging.info("Checked %d Markdown files and the reference contracts", pages)
    return [problem.replace(f"{root}/", "") for problem in problems]


def blocks(problem: str, language: str) -> bool:
    """A finding in another handbook does not stop the gate of this language."""
    owner = re.split(r"[/: ]", problem, maxsplit=1)[0]
    return owner not in DOMAINS - {language, "platform"}
