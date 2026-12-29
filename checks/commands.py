"""Run the fixed tool commands of the language gates."""

import logging
import os
import shlex
import subprocess
from pathlib import Path


def run(folder: Path, command: str, label: str = "") -> None:
    """Commands come from the registry. No shell and no user-provided text."""
    logging.info("[%s] %s", label or folder.name, command)
    env = os.environ | {"GOWORK": "off"}
    subprocess.run(shlex.split(command), cwd=folder, env=env, check=True, timeout=1800)  # noqa: S603 -- fixed commands from checks/languages.py
