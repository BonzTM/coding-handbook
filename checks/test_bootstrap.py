"""Exercise both sides of the template bootstrap with a small language."""

from checks.bootstrap import check_templates, destinations
from checks.languages import Language
from checks.test_checks import Scratch

SMALL = Language(
    gate="make verify",
    stages={},
    values={"<app>": "exampleservice", "<word>": "ready"},
    compile=("grep --quiet ready {sources}",),
)
INDEX = """| Template | Destination | Doc |
|---|---|---|
| [Makefile](Makefile) | `Makefile` | doc |
| [main.txt](main.txt) | `src/<app>/main.txt` | doc |
| [adr.md](adr.md) | `decisions/NNNN-<slug>.md` | doc |
"""


class BootstrapTests(Scratch):
    def setUp(self) -> None:
        super().setUp()
        self.domain = self.root / "small"
        self.write("small/templates/README.md", INDEX)
        self.write("small/templates/Makefile", "verify:\n\tgrep --quiet kept code.txt\n")
        self.write("small/templates/main.txt", "<word>\n")
        self.write("small/reference/exampleservice/code.txt", "kept\n")
        self.write("small/reference/exampleservice/Makefile", "verify:\n\tfalse\n")

    def test_index_gives_filled_destinations(self) -> None:
        found = destinations(self.domain / "templates", SMALL)
        self.assertEqual(sorted(found.values()), ["Makefile", "src/exampleservice/main.txt"])

    def test_templates_must_pass_the_gate_and_compile(self) -> None:
        check_templates(self.domain, SMALL)
        self.write("small/templates/main.txt", "<unknown>\n")
        with self.assertRaisesRegex(ValueError, "^small source templates: .*grep"):
            check_templates(self.domain, SMALL)
        self.write("small/templates/Makefile", "verify:\n\tfalse\n")
        with self.assertRaisesRegex(ValueError, "(?s)small tool templates.*small source templates"):
            check_templates(self.domain, SMALL)

    def test_an_empty_index_is_a_failure(self) -> None:
        self.write("small/templates/README.md", "# Templates\n")
        with self.assertRaisesRegex(ValueError, "lists no tool or source template"):
            check_templates(self.domain, SMALL)
