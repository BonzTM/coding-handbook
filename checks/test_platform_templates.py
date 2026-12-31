"""Run the driver skeleton and the proof check that projects copy."""

import importlib.util
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

from checks.test_checks import Scratch

PLATFORM = Path(__file__).resolve().parents[1] / "platform"
TEMPLATES = PLATFORM / "templates"
SPEC = importlib.util.spec_from_file_location("check_proof", TEMPLATES / "check-proof.py")
if SPEC is None or SPEC.loader is None:
    raise ImportError("check-proof.py")
proof = importlib.util.module_from_spec(SPEC)
sys.modules["check_proof"] = proof
SPEC.loader.exec_module(proof)

COMMIT = "a" * 40
BUILD = 'die "TODO(verify): build the program in $repo"'
START = 'die "TODO(verify): start the program"'
DRIVE = 'die "TODO(verify): use the program as a user does"'
SERVER = """base="http://127.0.0.1:$(free_port)"
  mkdir -p "$work/site" && echo hello >"$work/site/page"
  python3 -m http.server --bind 127.0.0.1 --directory "$work/site" "${base##*:}" \\
    >"$evidence/server.log" 2>&1 &
  pids+=("$!")
  wait_for 20 "the server" curl -fsS -m 2 "$base/page\""""


def read(path: str, _accept: str) -> str:
    """Answer like GitHub, with the real pages of this checkout."""
    if path.startswith("compare/"):
        return json.dumps({"status": "behind" if path.endswith(COMMIT) else "diverged"})
    name = path.partition("contents/platform/")[2].partition("?")[0]
    return (PLATFORM / name).read_text(encoding="utf-8")


def complete_body() -> str:
    body = (TEMPLATES / "pull-request-proof.md").read_text(encoding="utf-8")
    keys = {}
    for page in proof.PAGES:
        text = (PLATFORM / f"process/{page}.md").read_text(encoding="utf-8")
        keys[page] = text.rstrip().rpartition("Reading key: ")[2].strip("`")
        body = body.replace(f"{page}=", f"{page}={keys[page]}")
    body = body.replace("| | | | | |", "| a | b | red | green | log |")
    body = body.replace("- Handbook commit:", f"- Handbook commit: {COMMIT}")
    for name in proof.FIELDS:
        body = body.replace(f"- {name}:", f"- {name}: none")
    return body


class ProofTests(Scratch):
    def test_a_complete_section_passes(self) -> None:
        self.assertEqual(proof.check(complete_body(), read), [])
        self.assertEqual(proof.check(complete_body().replace("\n", "\r\n"), read), [])

    def test_the_empty_template_and_no_section_fail(self) -> None:
        empty = (TEMPLATES / "pull-request-proof.md").read_text(encoding="utf-8")
        self.assertEqual(len(proof.check(empty, read)), 2 + len(proof.FIELDS))
        self.assertEqual(len(proof.check("## Summary\nDone.", read)), 1)

    def test_each_wrong_part_is_named(self) -> None:
        for old, new, expected in (
            ("red-before-green", "guess", "reading key of agent-verification"),
            ("change-spec=", "other=", "reading key of change-spec"),
            (COMMIT, "b" * 40, "not on the main branch"),
            (COMMIT, "main", "full commit SHA"),
            ("- Not verified: none", "- Not verified:", "'Not verified:' is empty"),
            ("| red |", "| |", "claim 1 has an empty cell"),
            ("- Undo: none", "<!-- - Undo: none -->", "'Undo:' is empty"),
        ):
            with self.subTest(expected):
                body = complete_body()
                self.assertIn(old, body)
                errors = proof.check(body.replace(old, new), read)
                self.assertEqual([expected in error for error in errors], [True], errors)


class DriverTests(Scratch):
    def drive(self, check: str | None, **settings: str) -> subprocess.CompletedProcess[str]:
        """Run the skeleton as it is, or with a small server and one check."""
        driver = self.root / "scripts/verify-runtime.sh"
        driver.parent.mkdir(exist_ok=True)
        shutil.copy(TEMPLATES / "verify-runtime.sh", driver)
        if check is not None:
            text = driver.read_text(encoding="utf-8").replace(BUILD, ":").replace(START, SERVER)
            text = text.replace(DRIVE, f'call page "$base/page"\n  {check}')
            driver.write_text(text, encoding="utf-8")
        return subprocess.run(  # noqa: S603 -- the driver under test
            [str(driver)],
            env={**os.environ, "TMPDIR": str(self.root), **settings},
            capture_output=True,
            text=True,
            check=False,
            timeout=40,
        )

    def test_the_unfinished_driver_cannot_pass(self) -> None:
        result = self.drive(None)
        self.assertEqual((result.returncode, "PASS" in result.stdout), (2, False))

    def test_the_completed_driver_tells_right_from_wrong(self) -> None:
        good = self.drive('check "page: hello" page.body has page.body hello')
        self.assertEqual((good.returncode, good.stdout[:4]), (0, "PASS"), good.stderr)
        bad = self.drive('check "page: hello" page.body has page.body goodbye')
        self.assertEqual((bad.returncode, bad.stdout[:4]), (1, "FAIL"), bad.stderr)
        self.assertEqual(self.drive(":").returncode, 2, "a run without a check is no proof")
        self.assertEqual(list(self.root.glob("verify-work.*")), [])

    def test_the_program_gets_its_own_home(self) -> None:
        home = self.root / "real-home"
        home.mkdir()
        check = 'touch "$HOME/marker"; check "home" page.body test -f "$work/home/marker"'
        result = self.drive(check, HOME=str(home))
        self.assertEqual((result.returncode, list(home.iterdir())), (0, []), result.stderr)

    def test_a_worker_that_ignores_sigterm_is_stopped(self) -> None:
        worker = """bash -c 'trap "" TERM; echo $$ >"$0"; while :; do sleep 1; done'"""
        check = f"""{worker} "$repo/worker.pid" &
  pids+=("$!")
  wait_for 5 "the worker" test -s "$repo/worker.pid"
  check "page" page.body has page.body hello"""
        self.assertEqual(self.drive(check).returncode, 0)
        worker_id = int((self.root / "worker.pid").read_text(encoding="utf-8"))
        with self.assertRaises(ProcessLookupError):
            os.kill(worker_id, 0)

    def test_a_missing_temporary_folder_stops_the_run(self) -> None:
        result = self.drive(":", TMPDIR=str(self.root / "absent"), EVIDENCE_DIR=str(self.root))
        self.assertEqual(result.returncode, 2)
        self.assertIn("temporary folder", result.stderr)
