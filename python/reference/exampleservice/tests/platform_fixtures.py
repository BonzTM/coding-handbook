"""Compare real output with the shared contract by member name and JSON type."""

import json
from pathlib import Path
from typing import Any

_DIRECTORY = Path(__file__).parent / "platform-fixtures"


def load(name: str) -> dict[str, Any]:
    """Read one fixture."""
    content: dict[str, Any] = json.loads((_DIRECTORY / name).read_text(encoding="utf-8"))
    return content


def shape(value: object) -> object:
    """Reduce a JSON value to its member names and types."""
    if isinstance(value, dict):
        return {name: shape(member) for name, member in value.items()}
    if isinstance(value, list):
        return [shape(value[0])] if value else []
    if isinstance(value, bool) or value is None:
        return type(value).__name__
    return "number" if isinstance(value, int | float) else type(value).__name__
