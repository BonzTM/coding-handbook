"""Exercise both sides of the version-home rule."""

from checks.test_checks import Scratch
from checks.versions import Home, Use, agrees, check_versions

GO = Home(
    "Go",
    "golang/Dockerfile",
    r"FROM golang:([\d.]+)",
    (Use("golang/*go.mod", r"^go ([\d.]+)", 2), Use("*.yml", r"postgres:(\S+)", 2)),
    r"\bGo (\d+\.\d+(?:\.\d+)?\+?)",
)
FLOOR = Home("Go floor", "golang/floor", r"([\d.]+)", (), GO.prose, is_floor=True)


class VersionTests(Scratch):
    def problems(self, homes: tuple[Home, ...] = (GO,)) -> list[str]:
        files = {file for file in self.root.rglob("*") if file.is_file()}
        return check_versions(self.root, files, homes)

    def setUp(self) -> None:
        super().setUp()
        self.write("golang/Dockerfile", "FROM golang:1.27.5 AS build\n")

    def test_files_must_agree_with_the_home(self) -> None:
        self.write("golang/reference/app/go.mod", "go 1.27.0\n")
        self.assertEqual(self.problems(), [])
        self.write("golang/reference/app/go.mod", "go 1.26.4\n")
        self.assertIn(
            "app/go.mod:1 uses Go 1.26.4; golang/Dockerfile says 1.27.5", self.problems()[0]
        )

    def test_prose_may_only_explain_older_features(self) -> None:
        self.write(
            "golang/README.md",
            "Go 1.24 added `omitzero`. Iterators (Go 1.23+) are lazy. Go 1.27 builds this.\n",
        )
        self.assertEqual(self.problems(), [])
        for bad in ("Install Go 1.26.", "Use Go 1.26.4 here.", "This needs Go 1.28+."):
            with self.subTest(bad=bad):
                self.write("golang/README.md", bad)
                self.assertIn("golang/README.md:1 names", self.problems()[0])

    def test_records_and_other_languages_are_out_of_scope(self) -> None:
        self.write("golang/decisions/0001-go.md", "We chose Go 1.20.")
        self.write("godot/README.md", "Godot tools use Go 1.20.")
        self.assertEqual(self.problems(), [])
        self.write("README.md", "Install Go 1.20.")
        self.assertIn("README.md:1", self.problems()[0])

    def test_a_plus_states_the_floor(self) -> None:
        self.write("golang/floor", "1.25")
        self.write("golang/README.md", "Supports Go 1.25+.")
        self.assertEqual(self.problems((GO, FLOOR)), [])
        self.write("golang/README.md", "Supports Go 1.24+.")
        self.assertEqual(len(self.problems((GO, FLOOR))), 1)

    def test_version_spellings(self) -> None:
        self.assertTrue(agrees("3.11", "py311"))
        self.assertTrue(agrees("19.0-alpine", "19.0-alpine", 2))
        self.assertTrue(agrees("19.0-alpine", "19", 2))
        self.assertFalse(agrees("19.0-alpine", "19.0-trixie", 2))
        self.assertFalse(agrees("19.0-alpine", "16-alpine", 2))

    def test_a_home_must_state_its_version(self) -> None:
        self.write("golang/Dockerfile", "FROM scratch\n")
        with self.assertRaisesRegex(ValueError, "does not state the Go version"):
            self.problems()
