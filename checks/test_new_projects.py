"""Exercise both sides of the generator probe with a small language."""

import subprocess

from checks.languages import Generator, Language
from checks.new_projects import check_new_project, shapes
from checks.test_checks import Scratch

SMALL = Language(
    gate="make verify",
    stages={},
    generator=Generator(
        "new.sh",
        r"(?m)^shape=(\w+)$",
        "sh {source} {shape} {project}",
        install={"locked": "make locked", "*": "make open"},
    ),
)
SCRIPT = """shape=locked
shape=plain
mkdir -p "$2"
printf 'locked open:\\n\\ttouch %s-$@\\n\\nverify:\\n\\ttest -e plain-open -o -e locked-locked\\n' "$1" > "$2/Makefile"
"""


class GeneratorTests(Scratch):
    def test_each_shape_is_created_installed_and_verified(self) -> None:
        self.write("new.sh", SCRIPT)
        self.assertEqual(shapes(self.root, SMALL), ["locked", "plain"])
        for shape in ("locked", "plain"):
            check_new_project(self.root, SMALL, shape)

    def test_a_failure_in_any_step_is_reported(self) -> None:
        for old, new in (
            ("mkdir", "exit 3; mkdir"),
            ("touch", "exit 1; touch"),
            ("test -e", "false -e"),
        ):
            with self.subTest(new=new), self.assertRaises(subprocess.CalledProcessError):
                self.write("new.sh", SCRIPT.replace(old, new))
                check_new_project(self.root, SMALL, "plain")

    def test_a_missing_shape_is_a_failure(self) -> None:
        self.write("new.sh", "exit 0\n")
        with self.assertRaisesRegex(ValueError, "offers no shape"):
            shapes(self.root, SMALL)
        self.write("new.sh", SCRIPT)
        with self.assertRaisesRegex(ValueError, "creates no other project"):
            check_new_project(self.root, SMALL, "other")
