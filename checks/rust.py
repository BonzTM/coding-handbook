"""Compare the Rust lint and gate policy, which is spread over files that cannot be equal."""

import tomllib
from pathlib import Path
from typing import Any

DENY_WARNINGS = "\nexport CARGO_BUILD_WARNINGS := deny\n"


def read(file: Path) -> dict[str, Any]:
    return tomllib.loads(file.read_text(encoding="utf-8"))


def lints(manifest: Path) -> object:
    """A workspace keeps its lints in another table than a single package."""
    settings = read(manifest)
    return settings.get("workspace", settings).get("lints")


def compare_core(templates: Path, core: Path) -> list[str]:
    errors: list[str] = []
    if read(core / "clippy.toml") != read(templates / "core-clippy.toml"):
        errors.append(f"{core} clippy.toml differs from the template")
    if read(core / "Cargo.toml").get("lints") != {"workspace": True}:
        errors.append(f"{core} does not inherit the workspace lints")
    return errors


def compare_policy(templates: Path, folder: Path) -> list[str]:
    errors = [
        f"{source}/Makefile does not deny warnings"
        for source in (templates, folder)
        if DENY_WARNINGS not in (source / "Makefile").read_text(encoding="utf-8")
    ]
    if lints(folder / "Cargo.toml") != lints(templates / "Cargo.toml.txt"):
        errors.append(f"{folder} lints differ from the template")
    for core in folder.glob("crates/core"):
        errors.extend(compare_core(templates, core))
    return errors
