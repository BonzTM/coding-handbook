"""Check GitHub workflows, including the ones that the templates install."""

import re
from pathlib import Path

PINNED = re.compile(r"[\w.-]+/[\w./-]+@[0-9a-f]{40} +# v\d+\.\d+\.\d+")


def workflows(root: Path, files: set[Path]) -> list[Path]:
    return sorted(
        file
        for file in files
        if file.suffix in {".yml", ".yaml"}
        and (
            root / ".github" in file.parents
            or (file.parent.name == "templates" and file.name.startswith("github-workflows-"))
        )
    )


def check_actions(text: str) -> list[str]:
    uses = re.findall(r"^[ -]*uses: *([^\n]+?) *$", text, re.MULTILINE)
    return [
        f"action {action} needs a full commit SHA and a comment such as # v1.2.3"
        for action in uses
        if not action.startswith("./") and not PINNED.fullmatch(action)
    ]


def check_limits(text: str) -> list[str]:
    errors: list[str] = []
    if re.search(r"continue-on-error: *(?!false)", text):
        errors.append("continue-on-error hides a failed step")
    if not re.search(r"^permissions:|^    permissions:", text, re.MULTILINE):
        errors.append("no permissions block")
    if not re.search(r"^concurrency:|^    concurrency:", text, re.MULTILINE):
        errors.append("no concurrency group")
    jobs = len(re.findall(r"^    runs-on:", text, re.MULTILINE))
    if len(re.findall(r"^    timeout-minutes:", text, re.MULTILINE)) < jobs:
        errors.append("a job has no timeout-minutes")
    return errors


def check_workflow(text: str) -> list[str]:
    """A composite action has no triggers, permissions or jobs. Only its actions need checks."""
    is_workflow = bool(re.search(r"^on:", text, re.MULTILINE))
    return [*check_actions(text), *(check_limits(text) if is_workflow else [])]


def check_ci_gate(text: str, gate: str) -> list[str]:
    errors: list[str] = []
    if not re.search(rf"^ +(?:- )?run: {re.escape(gate)} *(?:#.*)?$", text, re.MULTILINE):
        errors.append(f"does not run {gate}")
    errors.extend(
        f"does not run on {event}"
        for event in ("push", "pull_request")
        if not re.search(rf"^  {event}:|^on: \[[^\]]*\b{event}\b", text, re.MULTILINE)
    )
    return errors


def job_languages(text: str, job: str) -> list[str]:
    body = re.search(rf"^  {job}:\n((?:    .*\n|\n)*)", text, re.MULTILINE)
    matrix = re.search(r"language: \[([^\]]*)\]", body[1] if body else "")
    return re.findall(r"[\w-]+", matrix[1]) if matrix else []


def check_matrix(text: str, job: str, command: str, expected: list[str]) -> list[str]:
    """A handbook job must run its command for exactly the expected languages."""
    listed = job_languages(text, job)
    errors = [f"job {job} does not cover {name}" for name in expected if name not in listed]
    errors.extend(f"job {job} has nothing to run for {n}" for n in listed if n not in expected)
    if not re.search(rf"^ +- run: {re.escape(command)}$", text, re.MULTILINE):
        errors.append(f"does not run {command}")
    return errors


def check_database_probes(root: Path, files: set[Path]) -> list[str]:
    """Require a TCP probe. The image starts a temporary server on the socket, then restarts."""
    return [
        f"{file.relative_to(root)}:{number} pg_isready needs -h 127.0.0.1"
        for file in sorted(file for file in files if file.suffix in {".yml", ".yaml"})
        for number, line in enumerate(file.read_text(encoding="utf-8").splitlines(), start=1)
        if "pg_isready" in line and " -h " not in line
    ]


def check_required_job(text: str) -> list[str]:
    """One job must need every other job and compare each result with success."""
    jobs = dict(
        re.findall(
            r"^  ([\w-]+):\n((?:    .*\n|\n)+)", text.partition("\njobs:\n")[2], re.MULTILINE
        )
    )
    body = jobs.pop("required", "")
    needs = re.search(r"^    needs: \[([^\]]*)\]", body, re.MULTILINE)
    listed = re.findall(r"[\w-]+", needs[1]) if needs else []
    errors = [f"job required does not need {name}" for name in jobs if name not in listed]
    if not re.search(r"^    if: always\(\)$", body, re.MULTILINE):
        errors.append("job required is skipped, and so passes, when another job fails")
    expected = " ".join(["success"] * len(listed))
    joined = "RESULTS: ${{ join(needs.*.result, ' ') }}" in body
    if not joined or f'run: test "$RESULTS" = "{expected}"' not in body:
        errors.append("job required does not compare every result with success")
    return errors
