"""Exercise both sides of the generator probe with a small language."""

from checks.languages import Generator, Language
from checks.new_projects import check_new_projects
from checks.test_checks import Scratch

SMALL = Language(
    gate="make verify",
    stages={},
    generator=Generator("new.sh", r"(?m)^shape=(\w+)$", "sh {source} {shape} {project}"),
)
SCRIPT = """shape=good
shape=other
mkdir -p "$2"
printf 'verify:\\n\\ttest %s != broken\\n' "$1" > "$2/Makefile"
"""


class GeneratorTests(Scratch):
    def test_each_shape_must_be_created_and_pass(self) -> None:
        self.write("new.sh", SCRIPT)
        check_new_projects(self.root, SMALL)
        self.write("new.sh", f"shape=broken\n{SCRIPT}")
        with self.assertRaisesRegex(ValueError, "^new broken project: make verify failed"):
            check_new_projects(self.root, SMALL)
        self.write("new.sh", "shape=good\nexit 3\n")
        with self.assertRaisesRegex(ValueError, "^new good project: sh .* failed"):
            check_new_projects(self.root, SMALL)

    def test_a_generator_without_shapes_is_a_failure(self) -> None:
        self.write("new.sh", "exit 0\n")
        with self.assertRaisesRegex(ValueError, "offers no shape"):
            check_new_projects(self.root, SMALL)
