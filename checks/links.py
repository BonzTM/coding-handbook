"""Check local Markdown links, headings and handbook placeholders."""

import re
from pathlib import Path
from urllib.parse import unquote

HANDBOOK_URL = "<HANDBOOK_URL>"
INLINE = re.compile(r"\]\(\s*<?([^\s)>]+)>?(?:\s+[\"'(][^)]*[\"')])?\s*\)")
INLINE_HANDBOOK = re.compile(rf"\]\(({HANDBOOK_URL}[^\s)]*)")
DEFINITION = re.compile(r"^ {0,3}\[([^\]]+)\]: +(\S+)", re.MULTILINE)
REFERENCE = re.compile(r"(?<!\\)\[[^\[\]]+\]\[([^\[\]]*)\]")
HTML = re.compile(r"<(?:a|img)\s[^>]*(?:href|src)=[\"']([^\"']+)[\"']", re.IGNORECASE)
INDEX_ROW = re.compile(r"^\| \[[^\]]+\]\(([^)]+)\) \| `([^`]+)`", re.MULTILINE)
OTHER_SPELLING = re.compile(
    r"<(?!HANDBOOK_URL>)(?=[^<>\n]*(?:url|path))[^<>\n]*handbook[^<>\n]*>", re.IGNORECASE
)


def prose(page: Path) -> str:
    return re.sub(r"(?ms)^[ ]{0,3}```.*?^[ ]{0,3}```[^\n]*", "", page.read_text(encoding="utf-8"))


def anchors(page: Path) -> set[str]:
    titles = re.findall(r"(?m)^#{1,6} +(.+)$", prose(page))
    return {re.sub(r"[^\w -]", "", title.lower()).strip().replace(" ", "-") for title in titles}


def links(text: str) -> tuple[list[str], list[str]]:
    """Return the link targets and the reference labels that have no definition."""
    text = re.sub(r"`[^`\n]*`", "", text)
    definitions = dict(DEFINITION.findall(text))
    labels = {label.lower() for label in definitions}
    unknown = [label for label in REFERENCE.findall(text) if label and label.lower() not in labels]
    handbook = INLINE_HANDBOOK.findall(text)
    text = INLINE_HANDBOOK.sub("](", text)
    found = [*handbook, *INLINE.findall(text), *HTML.findall(text)]
    return [*found, *definitions.values()], unknown


def is_template(page: Path) -> bool:
    return page.parent.name == "templates" and page.name != "README.md"


def template_index(templates: Path) -> dict[Path, str]:
    """Read where each template goes in a new project."""
    index = templates / "README.md"
    rows = INDEX_ROW.findall(index.read_text(encoding="utf-8")) if index.is_file() else []
    return {templates / name: target for name, target in rows}


def installed(page: Path, path: str) -> Path | None:
    """Find the template that a project-relative link reaches after installation."""
    if path == "decisions/":
        return page.parent.parent / "decisions"
    targets = {target: template for template, target in template_index(page.parent).items()}
    return targets.get(path)


def destination(page: Path, path: str) -> Path:
    if path.startswith(HANDBOOK_URL):
        return (page.parent.parent / path.removeprefix(HANDBOOK_URL).lstrip("/")).resolve()
    if not path:
        return page
    target = installed(page, path) if is_template(page) else None
    return target or (page.parent / path).resolve()


def check_link(page: Path, link: str, root: Path, targets: set[Path]) -> str:
    if re.match(r"^(?:[a-zA-Z][a-zA-Z0-9+.-]*:|//)", link):
        return ""
    if link.startswith("<") and not link.startswith(HANDBOOK_URL):
        return ""  # A placeholder that the project replaces, such as <REPO_URL>.
    path, _, anchor = unquote(link).partition("#")
    if is_template(page) and path.startswith("../"):
        return f"link {link} is dead after installation; use {HANDBOOK_URL}"
    target = destination(page, path)
    if target not in targets or not target.is_relative_to(root):
        return f"missing target {link}"
    if anchor and target.suffix == ".md" and anchor not in anchors(target):
        return f"missing heading {link}"
    return ""


def check_links(root: Path, files: set[Path]) -> list[str]:
    errors: list[str] = []
    targets = files | {parent for file in files for parent in file.parents}
    for page in sorted(p for p in files if p.suffix == ".md"):
        found, unknown = links(prose(page))
        problems = [check_link(page, link, root, targets) for link in found]
        problems.extend(f"undefined link reference [{label}]" for label in unknown)
        if is_template(page):
            text = page.read_text(encoding="utf-8")
            problems.extend(
                f"placeholder {other} must be {HANDBOOK_URL}"
                for other in OTHER_SPELLING.findall(text)
            )
        errors.extend(f"{page.relative_to(root)} {problem}" for problem in problems if problem)
    return errors
