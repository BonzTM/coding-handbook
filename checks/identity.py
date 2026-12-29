"""Compare each copy of the local identity provider with the one in platform/."""

import re
from pathlib import Path

FOLDER = "local-identity"
RESOURCE = re.compile(r'^AUDIENCE = "([a-z][a-z0-9-]*)"', re.MULTILINE)
HANDBOOK_PATH = re.compile(r"README\.md|\.\./")


def resource(folder: Path) -> str:
    script = folder / "get_token.py"
    found = RESOURCE.search(script.read_text(encoding="utf-8")) if script.is_file() else None
    return found[1] if found else ""


def same_text(original: str, copy: str) -> bool:
    """A copy may reword only a line that points into the handbook."""
    pairs = list(zip(original.splitlines(), copy.splitlines(), strict=False))
    return len(original.splitlines()) == len(copy.splitlines()) and all(
        ours == theirs or HANDBOOK_PATH.search(ours) for ours, theirs in pairs
    )


def compare(original: Path, copy: Path) -> list[str]:
    name, own_name = resource(original), resource(copy)
    if not name or not own_name:
        return [f"{copy} states no AUDIENCE in get_token.py"]
    expected = {file.name for file in original.iterdir()} - {"README.md"}
    actual = {file.name for file in copy.iterdir() if file.is_file()} - {"README.md"}
    errors = [f"{copy} has no {file}" for file in sorted(expected - actual)]
    errors.extend(f"{copy}/{file} is not in {original}" for file in sorted(actual - expected))
    for file in sorted(expected & actual):
        text = (copy / file).read_text(encoding="utf-8")
        text = re.sub(rf"\b{re.escape(own_name)}\b", name, text)
        if not same_text((original / file).read_text(encoding="utf-8"), text):
            errors.append(f"{copy / file} differs from {original / file}")
    return errors


def check_identity(root: Path, files: set[Path]) -> list[str]:
    original = root / "platform" / FOLDER
    copies = {file.parent for file in files if file.parent.name == FOLDER} - {original}
    return [error for copy in sorted(copies) for error in compare(original, copy)]
