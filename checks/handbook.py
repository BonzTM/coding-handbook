"""Validate local handbook contracts. No network or third-party modules."""

import json
import logging
import re
import subprocess
import tomllib
from pathlib import Path
from urllib.parse import unquote

GATES = {
    "golang": "make verify",
    "python": "make verify",
    "csharp": "pwsh ./verify.ps1",
    "typescript": "npm run verify",
    "rust": "make verify",
}


def projects(domain: Path) -> list[Path]:
    folders = sorted(
        p for p in (domain / "reference").iterdir() if p.is_dir() and not p.name.startswith(".")
    )
    if not folders:
        raise ValueError(f"No reference packages under {domain}")
    return folders


def inventory(root: Path) -> set[Path]:
    output = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],  # noqa: S607 -- use the workstation Git installation
        cwd=root,
        timeout=20,
    )
    return {root / entry for entry in output.decode().split("\0") if entry}


def prose(page: Path) -> str:
    return re.sub(r"(?ms)^[ ]{0,3}```.*?^[ ]{0,3}```[^\n]*", "", page.read_text(encoding="utf-8"))


def anchors(page: Path) -> set[str]:
    titles = re.findall(r"(?m)^#{1,6} +(.+)$", prose(page))
    return {re.sub(r"[^\w -]", "", title.lower()).strip().replace(" ", "-") for title in titles}


def destination(page: Path, path: str) -> Path:
    if page.parent.name == "templates" and path.startswith(("<HANDBOOK_URL>", "<handbook-url>")):
        return page.parent.parent / path.partition("/")[2]
    if not path:
        return page
    if page.parent.name == "templates" and page.name.startswith("project-"):
        if path in {"AGENTS.md", ".github/CODEOWNERS"}:
            return (
                page.parent
                / {"AGENTS.md": "project-agents.md", ".github/CODEOWNERS": "codeowners.md"}[path]
            )
        if path == "decisions/":
            return page.parent.parent / "decisions"
    return (page.parent / path).resolve()


def check_links(root: Path, files: set[Path]) -> list[str]:
    errors: list[str] = []
    directories = {parent for file in files for parent in file.parents}
    targets = files | directories
    for page in sorted(p for p in files if p.suffix == ".md"):
        for link in re.findall(r"\]\(([^\s)]+)\)", prose(page)):
            if re.match(r"^(?:[a-zA-Z][a-zA-Z0-9+.-]*:|//)", link):
                continue
            path, _, anchor = unquote(link).partition("#")
            target = destination(page, path)
            if target not in targets or not target.is_relative_to(root):
                errors.append(f"{page.relative_to(root)} missing target {link}")
            elif anchor and target.suffix == ".md" and anchor not in anchors(target):
                errors.append(f"{page.relative_to(root)} missing heading {link}")
    return errors


def check_routes(text: str) -> list[str]:
    section = text.partition("## Change Routing\n")[2].split("\n## ", 1)[0]
    rows = [line for line in section.splitlines() if line.startswith("|")]
    header = "| Change Type | Start Here | Also Update | Verify Or Confirm |"
    if not rows[2:] or rows[0] != header:
        return ["missing change routing table"]
    errors: list[str] = []
    for row in rows[2:]:
        cells = re.split(r"(?<!\\)\|", row.strip("|"))
        if len(cells) != len(header.strip("|").split("|")) or not all(
            cell.strip() for cell in cells
        ):
            errors.append(f"invalid routing row {row}")
    return errors


def check_indexes(domain: Path, files: set[Path]) -> list[str]:
    errors: list[str] = []
    for folder in ("checklists", "recipes", "templates", "decisions"):
        index = domain / folder / "README.md"
        content = prose(index)
        children = sorted(p for p in files if p.parent == index.parent and p != index)
        errors.extend(
            f"{index} does not list {file.name}" for file in children if file.name not in content
        )
    return errors


def verify_makefile(source: Path, language: str) -> None:
    makefile = (source / "Makefile").read_text()
    target = re.search(r"^verify: ([^#\n]+)", makefile, re.MULTILINE)
    stages = target[1].split() if target else []
    required = {
        "python": "lock-check sync format-check lint imports types test audit",
        "golang": "tidy-check fmt-check lint vet test race vuln build",
        "rust": "lock-check fmt-check lint test doc deny build",
    }[language].split()
    if [stage for stage in stages if stage in required] != required:
        raise ValueError(f"{source} missing or reordered verify stages")
    if language == "python":
        tool = tomllib.loads((source / "pyproject.toml").read_text())["tool"]
        if not tool["importlinter"]["contracts"] or "\tuv run lint-imports" not in makefile:
            raise ValueError(f"{source} missing import contracts")
    if language == "rust" and "\nexport CARGO_BUILD_WARNINGS := deny\n" not in makefile:
        raise ValueError(f"{source} does not deny warnings")


def verify_typescript(templates: Path, folder: Path) -> None:
    starter = json.loads((templates / "package.json.txt").read_text())
    actual = json.loads((folder / "package.json").read_text())
    for key in ("verify", "lint"):
        if actual["scripts"][key] != starter["scripts"][key]:
            raise ValueError(f"{folder} {key} differs from template")
    if "node check-imports.mjs" not in actual["scripts"]["lint"]:
        raise ValueError(f"{folder} import check missing")
    for key in ("typescript", "typescript-eslint"):
        if starter["devDependencies"][key] != actual["devDependencies"][key]:
            raise ValueError(f"{folder} {key} differs from template")
    for key in ("zod", "fastify"):
        if (
            key in actual["dependencies"]
            and starter["dependencies"][key] != actual["dependencies"][key]
        ):
            raise ValueError(f"{folder} {key} differs from template")
    same_file(folder, templates, "check-imports.mjs")
    same_file(folder, templates, ".nvmrc")


def lint_table(manifest: Path) -> dict[str, object]:
    settings = tomllib.loads(manifest.read_text())
    table: dict[str, object] = settings.get("workspace", settings)["lints"]
    return table


def verify_rust(templates: Path, folder: Path) -> None:
    for name in ("clippy.toml", "rust-toolchain.toml"):
        same_file(folder, templates, name)
    if lint_table(folder / "Cargo.toml") != lint_table(templates / "Cargo.toml.txt"):
        raise ValueError(f"{folder} lints differ from the template")
    policy = tomllib.loads((templates / "core-clippy.toml").read_text())
    for core in folder.glob("crates/core"):
        if tomllib.loads((core / "clippy.toml").read_text()) != policy:
            raise ValueError(f"{core} clippy policy differs from the template")
        if not tomllib.loads((core / "Cargo.toml").read_text())["lints"]["workspace"]:
            raise ValueError(f"{core} does not inherit the workspace lints")
    channel = tomllib.loads((templates / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    for image in (templates / "Dockerfile", folder / "Dockerfile"):
        if image.is_file() and f"FROM rust:{channel}-" not in image.read_text():
            raise ValueError(f"{image} does not build with Rust {channel}")


def verify_project(domain: Path, folder: Path) -> None:
    name = domain.name
    templates = domain / "templates"
    if name in ("golang", "python", "rust"):
        for source in (templates, folder):
            verify_makefile(source, name)
    if name == "typescript":
        verify_typescript(templates, folder)
    if name == "rust":
        verify_rust(templates, folder)
    if name == "csharp":
        same_file(folder, templates, "verify.ps1")
        if list(folder.glob("src/*/*.Api.csproj")):
            same_file(folder, templates, "ApiBoundary.targets")


def same_file(folder: Path, templates: Path, name: str) -> None:
    if (folder / name).read_bytes() != (templates / name).read_bytes():
        raise ValueError(f"{folder / name} differs from the template")


def verify_docs(root: Path) -> None:
    files = inventory(root)
    missing = sorted(p for p in files if not p.is_file())
    if missing:
        raise ValueError(f"missing files: {missing}")
    errors = check_links(root, files)
    domains = {p.parent for p in files if p.name == "AGENTS.md" and p.parent.parent == root}
    required = {*GATES, "game-design", "godot"}
    if missing_domains := required.difference(folder.name for folder in domains):
        raise ValueError(f"Missing domain instructions {sorted(missing_domains)}")
    for domain in sorted(domains):
        if f"{domain.name}/AGENTS.md" not in prose(root / "AGENTS.md"):
            errors.append(f"Missing root routing for {domain.name}")
        instructions = prose(domain / "AGENTS.md")
        errors.extend(f"{domain.name}: {error}" for error in check_routes(instructions))
        errors.extend(check_indexes(domain, files))
    for name, gate in GATES.items():
        domain = root / name
        workflow = prose(domain / "templates/github-workflows-ci.yml")
        command = "./verify.ps1" if name == "csharp" else gate
        if gate not in prose(domain / "AGENTS.md") or not re.search(
            rf"^ +[- ]*run: {re.escape(command)} *(?:#.*)?$", workflow, re.MULTILINE
        ):
            errors.append(f"{name} must document and run {gate}")
        for folder in projects(domain):
            verify_project(domain, folder)
    if errors:
        raise ValueError("\n".join(errors))
    logging.info(
        "Verified %d Markdown files and reference contracts", sum(p.suffix == ".md" for p in files)
    )
