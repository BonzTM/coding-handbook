"""Check that every file agrees with the one home of each version.

The home is a tool file that a build reads. Prose may name another version only to
explain a feature: "Go 1.24 added `omitzero`", or "Go 1.24+" next to the feature.
"""

import re
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from fnmatch import fnmatch
from pathlib import Path

FEATURE = re.compile(
    r"\b(?:add(?:s|ed)|introduc(?:es|ed)|since|new in|remov(?:es|ed)|deprecat(?:es|ed)"
    r"|chang(?:es|ed)|stabili[sz](?:es|ed)|obsolete|previous|before|earlier|until"
    r"|long-term-supported|end of life)\b",
    re.IGNORECASE,
)
ACCEPTED_RECORD = re.compile(r"decisions/\d{4}-")


@dataclass(frozen=True)
class Use:
    """A place that repeats the version. `parts` is the number of components to compare.

    In `glob`, a star also matches a slash.
    """

    glob: str
    pattern: str
    parts: int = 3


@dataclass(frozen=True)
class Home:
    name: str
    file: str
    pattern: str
    uses: tuple[Use, ...]
    prose: str = ""
    """How prose names the version. A trailing plus is part of the match."""
    is_floor: bool = False
    """The oldest supported version. Prose states it with a plus, so the plus must agree."""


HOMES = (
    Home(
        "Go",
        "golang/templates/Dockerfile",
        r"^FROM golang:([\d.]+)",
        (
            Use("golang/*/Dockerfile", r"^FROM golang:([\d.]+)"),
            Use("golang/*/go.mod", r"^go ([\d.]+)", 2),
            Use("go.work", r"^go ([\d.]+)", 2),
            Use("*.yml", r"go-version: *['\"]?([\d.]+)", 2),
        ),
        r"\bGo (\d+\.\d+(?:\.\d+)?\+?)",
    ),
    Home(
        ".NET",
        "csharp/templates/global.json",
        r'"version": "(\d+\.\d+)',
        (
            Use("csharp/*/Dockerfile", r"dotnet/(?:sdk|aspnet|runtime):(\d+\.\d+)"),
            Use("csharp/*/*.props", r"<TargetFrameworks?>net(\d+\.\d+)"),
            Use("csharp/*/*.csproj", r"<TargetFrameworks?>net(\d+\.\d+)"),
            Use("*.yml", r"dotnet-version: *['\"]?(\d+\.\d+)"),
        ),
        r"(?<!\w)\.NET (\d+(?:\.\d+)?\+?)",
    ),
    Home(
        "Node.js",
        "typescript/templates/.nvmrc",
        r"^v?([\d.]+)",
        (
            Use("typescript/*.nvmrc", r"^v?([\d.]+)"),
            Use("typescript/*/Dockerfile", r"^FROM node:([\d.]+)"),
            Use("typescript/*/package.json*", r'"node": "\D*(\d+)', 1),
            Use("typescript/*/package.json*", r'"@types/node": "\D*(\d+)', 1),
        ),
        r"\bNode(?:\.js)? v?(\d+(?:\.\d+)*\+?)",
    ),
    Home(
        "Python",
        "python/templates/python-version",
        r"^([\d.]+)",
        (
            Use("python/*python-version", r"^([\d.]+)"),
            Use("python/*/Dockerfile", r"^FROM python:([\d.]+)"),
        ),
        r"\bPython (\d+\.\d+(?:\.\d+)?\+?)",
    ),
    Home(
        "Python floor",
        "python/templates/pyproject.toml",
        r'requires-python = ">=([\d.]+)',
        (
            Use("python/*/pyproject.toml", r'requires-python = ">=([\d.]+)', 2),
            Use("python/*/pyproject.toml", r'^python_version = "([\d.]+)', 2),
            Use("python/*/pyproject.toml", r'^target-version = "(py\d+)', 2),
            Use("python/templates/github-workflows-*.yml", r'python-version: "([\d.]+)', 2),
        ),
        r"\bPython (\d+\.\d+(?:\.\d+)?\+?)",
        is_floor=True,
    ),
    Home(
        "uv",
        "python/templates/pyproject.toml",
        r'required-version = "\D*([\d.]+)',
        (
            Use("python/*/pyproject.toml", r'required-version = "\D*([\d.]+)', 2),
            Use("python/*/Dockerfile", r"astral-sh/uv:([\d.]+)", 2),
        ),
        r"\buv (\d+\.\d+(?:\.\d+)?\+?)",
    ),
    Home(
        "Rust",
        "rust/templates/rust-toolchain.toml",
        r'^channel = "([\d.]+)"',
        (
            Use("rust/*rust-toolchain.toml", r'^channel = "([\d.]+)"'),
            Use("rust/*Dockerfile", r"^FROM rust:([\d.]+)"),
            # An application supports only the pinned compiler. The library in examplecli states
            # its own floor.
            *(
                Use(f"rust/{manifest}", r'^rust-version = "([\d.]+)', 2)
                for manifest in (
                    "templates/Cargo.toml.txt",
                    "reference/exampleservice/Cargo.toml",
                    "reference/examplegrpc/Cargo.toml",
                    "reference/exampleworker/Cargo.toml",
                )
            ),
        ),
        r"\bRust (\d+\.\d+(?:\.\d+)?\+?)",
    ),
    Home(
        "Godot",
        "godot/reference/examplegame/tools/pins.env",
        r"^GODOT_VERSION=([\d.]+)",
        (Use("godot/*project.godot", r'config/features=PackedStringArray\("([\d.]+)', 2),),
        r"\bGodot (\d+(?:\.\d+)*\+?)",
    ),
    Home(
        "PostgreSQL",
        ".github/workflows/verify.yml",
        r"image: postgres:([\w.-]+)",
        tuple(
            Use(glob, r"(?<!@)\bpostgres:(\d[\w.-]*)", 2)
            for glob in ("*.yml", "*.cs", "*.ts", "*.py", "*.go", "*.rs", "*.md")
        ),
        r"\bPostgreSQL (\d+(?:\.\d+)?\+?)",
    ),
)


def components(version: str) -> list[str]:
    """Split a version. `py311` is the tool spelling of 3.11."""
    version = re.sub(r"^py(\d)(\d+)$", r"\1.\2", version).rstrip(".")
    return version.split(".")


def agrees(home: str, found: str, parts: int = 3) -> bool:
    expected, actual = components(home)[:parts], components(found)[:parts]
    if "-" not in found:
        expected = [part.partition("-")[0] for part in expected]
    return expected[: len(actual)] == actual


def states_floor(homes: Iterable[Home]) -> bool:
    return any(home.is_floor for home in homes)


def in_prose(home: Home, version: str, found: str) -> bool:
    """A plus means "this version or newer". The home may be newer unless it is the floor."""
    minimum = found.removesuffix("+")
    if agrees(version, minimum):
        return True
    order = [int(re.sub(r"\D.*", "", part) or 0) for part in components(version)]
    return (
        found.endswith("+") and not home.is_floor and list(map(int, components(minimum))) <= order
    )


def matches(root: Path, files: set[Path], glob: str, pattern: str) -> Iterator[tuple[str, str]]:
    for file in sorted(files):
        if not fnmatch(file.relative_to(root).as_posix(), glob):
            continue
        for number, line in enumerate(file.read_text(encoding="utf-8").splitlines(), start=1):
            for found in re.findall(pattern, line):
                yield f"{file.relative_to(root)}:{number}", found


def read_home(root: Path, home: Home) -> str:
    """Return the version, or nothing when the home does not state one."""
    file = root / home.file
    text = file.read_text(encoding="utf-8") if file.is_file() else ""
    found = re.search(home.pattern, text, re.MULTILINE)
    return found[1] if found else ""


def in_scope(page: Path, home: Home) -> bool:
    """A language owns the prose in its folder. Shared pages answer to every home."""
    owner, folder = Path(home.file).parts[0], page.parts[0]
    return folder in {owner, "platform", page.name} or owner == ".github"


def sentences(line: str) -> list[str]:
    return re.split(r"(?<=[.;:!?)|]) +", line)


def prose_versions(page: Path, pattern: str) -> Iterator[tuple[int, str]]:
    for number, line in enumerate(page.read_text(encoding="utf-8").splitlines(), start=1):
        for sentence in sentences(line):
            if not FEATURE.search(sentence):
                yield from ((number, found) for found in re.findall(pattern, sentence))


def check_prose(root: Path, files: set[Path], versions: dict[Home, str]) -> list[str]:
    errors: list[str] = []
    pages = sorted(
        file.relative_to(root)
        for file in files
        if file.suffix == ".md" and not ACCEPTED_RECORD.search(file.as_posix())
    )
    for pattern in dict.fromkeys(home.prose for home in versions if home.prose):
        homes = {home: version for home, version in versions.items() if home.prose == pattern}
        names = " or ".join(f"{home.name} {version}" for home, version in homes.items())
        errors.extend(
            f"{page}:{number} names {found}; the home says {names}"
            for page in pages
            if any(in_scope(page, home) for home in homes)
            for number, found in prose_versions(root / page, pattern)
            if not any(
                in_prose(home, version, found)
                for home, version in homes.items()
                if home.is_floor or not found.endswith("+") or not states_floor(homes)
            )
        )
    return errors


def check_versions(root: Path, files: set[Path], homes: tuple[Home, ...] = HOMES) -> list[str]:
    versions = {home: read_home(root, home) for home in homes}
    unknown = [home for home, version in versions.items() if not version]
    known = {home: version for home, version in versions.items() if version}
    errors = [f"{home.file} does not state the {home.name} version" for home in unknown]
    errors.extend(
        f"{place} uses {home.name} {found}; {home.file} says {version}"
        for home, version in known.items()
        for use in home.uses
        for place, found in matches(root, files, use.glob, use.pattern)
        if not agrees(version, found, use.parts)
    )
    return [*errors, *check_prose(root, files, known)]
