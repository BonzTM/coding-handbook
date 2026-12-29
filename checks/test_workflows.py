"""Exercise both sides of the workflow rules."""

import tempfile
import unittest
from pathlib import Path

from checks.workflows import (
    check_ci_gate,
    check_database_probes,
    check_matrix,
    check_required_job,
    check_workflow,
)

SHA = "3d3c42e5aac5ba805825da76410c181273ba90b1"
WORKFLOW = f"""on:
  push:
  pull_request:
permissions:
  contents: read
concurrency:
  group: ci
jobs:
  verify:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - uses: actions/checkout@{SHA} # v7.0.1
      - uses: ./.github/actions/setup
      - run: make verify # the gate
"""


class WorkflowTests(unittest.TestCase):
    def test_actions_need_a_commit_and_a_version(self) -> None:
        self.assertEqual(check_workflow(WORKFLOW), [])
        pinned = f"actions/checkout@{SHA} # v7.0.1"
        for bad in (
            "actions/checkout@v7",
            f"actions/checkout@{SHA}",
            f"actions/checkout@{SHA} # v7",
        ):
            with self.subTest(bad=bad):
                self.assertIn("full commit SHA", check_workflow(WORKFLOW.replace(pinned, bad))[0])

    def test_jobs_need_limits_and_must_not_hide_failures(self) -> None:
        for old, new, expected in (
            ("    timeout-minutes: 5\n", "", "timeout-minutes"),
            ("concurrency:\n  group: ci\n", "", "concurrency"),
            ("permissions:\n  contents: read\n", "", "permissions"),
            ("    steps:", "    continue-on-error: true\n    steps:", "hides a failed step"),
        ):
            with self.subTest(expected=expected):
                self.assertIn(expected, check_workflow(WORKFLOW.replace(old, new))[0])

    def test_composite_actions_need_only_pins(self) -> None:
        action = "runs:\n  using: composite\n  steps:\n    - uses: actions/setup-go@v7\n"
        self.assertEqual(len(check_workflow(action)), 1)

    def test_template_runs_the_gate_on_both_events(self) -> None:
        self.assertEqual(check_ci_gate(WORKFLOW, "make verify"), [])
        self.assertIn("does not run", check_ci_gate(WORKFLOW, "make test")[0])
        self.assertIn(
            "pull_request",
            check_ci_gate(WORKFLOW.replace("  pull_request:\n", ""), "make verify")[0],
        )

    def test_database_probes_use_tcp(self) -> None:
        with tempfile.TemporaryDirectory() as scratch:
            file = Path(scratch) / "compose.yml"
            file.write_text("test: pg_isready -h 127.0.0.1 -U app\n")
            self.assertEqual(check_database_probes(Path(scratch), {file}), [])
            file.write_text("test: pg_isready -U app\n")
            self.assertIn("compose.yml:1", check_database_probes(Path(scratch), {file})[0])

    def test_matrix_covers_every_language(self) -> None:
        text = "jobs:\n  references:\n    matrix:\n      language: [go, python]\n      - run: ./verify\n"
        self.assertEqual(check_matrix(text, "references", "./verify", ["go", "python"]), [])
        self.assertIn(
            "cover rust", check_matrix(text, "references", "./verify", ["go", "python", "rust"])[0]
        )
        self.assertIn(
            "nothing to run for python", check_matrix(text, "references", "./verify", ["go"])[0]
        )
        self.assertIn("cover go", check_matrix(text, "integration", "./verify", ["go"])[0])

    def test_one_job_must_judge_all_others(self) -> None:
        text = """on:
jobs:
  contracts:
    runs-on: x
  references:
    runs-on: x

  required:
    needs: [contracts, references]
    if: always()
    steps:
      - run: test "$RESULTS" = "success success"
        env:
          RESULTS: ${{ join(needs.*.result, ' ') }}
"""
        self.assertEqual(check_required_job(text), [])
        for old, new, expected in (
            ("[contracts, references]", "[contracts]", "does not need references"),
            ("    if: always()\n", "", "is skipped"),
            ('"success success"', '"success"', "does not compare"),
            ("join(needs.*.result, ' ')", "needs.contracts.result", "does not compare"),
        ):
            with self.subTest(expected=expected, new=new):
                self.assertIn(expected, "\n".join(check_required_job(text.replace(old, new))))
