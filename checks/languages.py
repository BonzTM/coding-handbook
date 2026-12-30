"""One entry for each language handbook. Every check reads this registry."""

from collections.abc import Callable, Mapping
from dataclasses import dataclass, field
from pathlib import Path

from checks.probes import check_csharp, check_godot, check_python, check_rust, check_typescript
from checks.rust import compare_policy

Commands = tuple[str, ...]


@dataclass(frozen=True)
class Suite:
    """Integration tests. A package has them when a file matches `glob` and contains `text`."""

    command: str
    glob: str
    text: str
    variable: str = ""


@dataclass(frozen=True)
class UnitTests:
    """The unit tests alone. `./verify <language> --repeat` runs them many times."""

    command: str
    failed: str
    """Pattern that finds the name of each failed test in the log."""
    prepare: Commands = ()
    """Commands that build, after `install`, what the runs share."""


@dataclass(frozen=True)
class Manifest:
    """A dependency manifest whose pins must match between the templates and the references."""

    template: str
    reference: str
    pin: str


@dataclass(frozen=True)
class Repeats:
    """Code that several references repeat. It must differ only in the name of the project."""

    globs: tuple[str, ...]
    own_name: str = ""
    """The name, in which `{reference}` stands for the folder of the reference."""
    references: tuple[str, ...] = ()
    """The references that repeat the code. Without a list, every reference is compared."""


@dataclass(frozen=True)
class Generator:
    """The program that creates a project. Each shape that it offers must pass the gate."""

    source: str
    shape: str
    """Pattern that finds the shapes in the source."""
    command: str
    """The call. It names `{source}`, `{shape}` and the new folder `{project}`."""
    install: Mapping[str, str] = field(default_factory=dict)
    """The command between creation and gate for a shape. `*` is every other shape."""


@dataclass(frozen=True)
class Language:
    """The parts of a language handbook that the checks need."""

    gate: str
    stages: Mapping[str, str]
    """Required gate stages in order. Each value is a pattern that the stage must run."""
    values: Mapping[str, str] = field(default_factory=dict)
    """Example values that turn the templates into a project named like the reference."""
    install: Commands = ()
    """Commands that a reference package needs before its gate."""
    relock: Commands = ()
    """Commands that refresh lock files after the templates replace a manifest."""
    compile: Commands = ()
    """Commands that compile the installed source templates, which replace `{sources}`.

    Without them, the probe must create and verify a new project.
    """
    generator: Generator | None = None
    starter: str = "templates"
    """Folder that holds the gate file which a new project copies."""
    ci_gate: str = ""
    """The gate as the CI template writes it, when it differs from `gate`."""
    copies: tuple[str, ...] = ()
    """Template files that every reference holding them must keep identical."""
    repeats: Repeats | None = None
    mirrors: tuple[str, ...] = ()
    """Template files that match the reference service after their placeholders are filled."""
    compare: Callable[[Path, Path], list[str]] | None = None
    """Compare the templates with one reference when whole files cannot be equal."""
    defaults: Mapping[str, str] = field(default_factory=dict)
    """Environment of every command. `{domain}` is the handbook folder of the language."""
    manifest: Manifest | None = None
    suite: Suite | None = None
    tests: UnitTests | None = None
    probe: Callable[[Path], None] | None = None

    def environment(self, domain: Path) -> dict[str, str]:
        return {name: value.format(domain=domain) for name, value in self.defaults.items()}

    def fill(self, text: str) -> str:
        """Replace the template placeholders with the example values."""
        for placeholder, value in self.values.items():
            text = text.replace(placeholder, value)
        return text


GO = Language(
    gate="make verify",
    stages={
        "tidy-check": r"go mod tidy -diff",
        "fmt-check": r"golangci-lint fmt --diff",
        "gen-check": r"generated code was stale.*exit 1",
        "lint": r"golangci-lint run$",
        "boundary-check": r"--build-tags boundaryprobe --enable-only depguard",
        "vet": r"go vet \./\.\.\.",
        "test": r"go test \./\.\.\.",
        "race": r"go test -race \./\.\.\.",
        "vuln": r"GOVERSION=.*govulncheck \./\.\.\.",
        "build": r"go build \./\.\.\.",
    },
    values={
        "github.com/org/repo": "github.com/example/exampleservice",
        "<app>": "exampleservice",
        "<org>": "example",
        "<repo>": "exampleservice",
    },
    generator=Generator(
        "templates/new-project.go",
        r'(?m)^\t\t"(\w+)": +\{',
        "go run {source} -shape {shape} -module github.com/acme/orders-{shape} -dest {project}",
    ),
    copies=("Makefile", "Dockerfile", ".dockerignore"),
    repeats=Repeats(
        (
            ".golangci.yml",
            "internal/auth/*.go",
            "internal/runtime/*.go",
            "internal/telemetry/*.go",
            "internal/testutil/*.go",
        ),
        "github.com/example/{reference}",
    ),
    mirrors=(".golangci.yml",),
    suite=Suite(
        "go test -count=1 -tags=integration ./...",
        "**/*_test.go",
        "//go:build integration",
        "TEST_DATABASE_URL",
    ),
    tests=UnitTests("go test -count=1 ./...", r"^ *--- FAIL: (\S+)"),
)

PYTHON = Language(
    gate="make verify",
    stages={
        "lock-check": r"uv lock --check",
        "sync": r"uv sync --(?:frozen|locked)",
        "format-check": r"ruff format --check",
        "lint": r"ruff check",
        "imports": r"lint-imports",
        "types": r"mypy",
        "test": r"pytest",
        "audit": r"pip-audit|uv audit",
    },
    values={
        "<app>": "exampleservice",
        "<distribution-name>": "exampleservice",
        "<one-line project purpose>": "Example service",
        "<SPDX-license-expression>": "MIT",
        "<team-or-author>": "Example",
        "<package>": "exampleservice",
        "<org>": "example",
        "<repo>": "exampleservice",
        "    <required_field>: <type>\n": "",
        "<REQUIRED_NON_SECRET_KEY>=<safe-example>\n": "",
    },
    relock=("uv lock",),
    compile=("uv sync --frozen", "uv run mypy --follow-imports=silent {sources}"),
    manifest=Manifest(
        "pyproject.toml", "pyproject.toml", r'"([A-Za-z0-9_.-]+)(?:\[[^\]]*\])?==([^";]+)'
    ),
    suite=Suite("make test-integration", "tests/**/*.py", "mark.integration"),
    tests=UnitTests(
        "uv run --frozen pytest -q -p no:cacheprovider", r"^(?:FAILED|ERROR) (.+?)(?: - |$)"
    ),
    probe=check_python,
)

CSHARP = Language(
    gate="pwsh ./verify.ps1",
    ci_gate="./verify.ps1",
    stages={
        "restore": r"dotnet restore --locked-mode",
        "format": r"dotnet format --verify-no-changes",
        "build": r"dotnet build .*-warnaserror",
        "test": r"dotnet test",
        "audit": r"dotnet (?:list package|package list) .*--vulnerable",
    },
    values={
        "<HANDBOOK_URL>": "csharp",
        "<App>": "Orders",
        "<app>": "orders",
        "<org>": "example",
        "<repo>": "orders",
    },
    generator=Generator(
        "templates/new-project.ps1",
        r"(?m)^    (\w+) += @\{",
        "pwsh {source} -Shape {shape} -Name Shop"
        " -Repository acme/orders-{shape} -Destination {project}",
    ),
    copies=(
        "verify.ps1",
        "ApiBoundary.targets",
        "Directory.Build.props",
        "Makefile",
        "global.json",
        "nuget.config",
        ".gitattributes",
        ".dockerignore",
    ),
    mirrors=(".editorconfig", "Dockerfile", "docker-compose.yml"),
    manifest=Manifest(
        "Directory.Packages.props",
        "Directory.Packages.props",
        r'PackageVersion Include="([^"]+)" Version="([^"]+)"',
    ),
    suite=Suite(
        "pwsh ./verify.ps1 -Integration",
        "tests/*IntegrationTests/*.csproj",
        "<Project",
    ),
    tests=UnitTests(
        "dotnet test --test-modules artifacts/bin/*/release/*.UnitTests.dll",
        r"^ *failed (.+?) \(\d",
        prepare=("pwsh ./verify.ps1 -Stage build",),
    ),
    probe=check_csharp,
)

TYPESCRIPT = Language(
    gate="npm run verify",
    stages={
        "format:check": r"prettier --check",
        "lint": r"eslint \. .*--max-warnings 0.* && node check-imports\.mjs",
        "typecheck": r"tsc\b",
        "test": r"vitest run",
        "audit": r"npm audit",
        "build": r"tsc\b|vite build",
    },
    values={
        "<PACKAGE_NAME>": "exampleservice",
        "<APP_NAME>": "exampleservice",
        "<ORG>": "example",
        "<REPOSITORY>": "exampleservice",
        "<SOURCE_URL>": "https://github.com/example/exampleservice",
        "<IMAGE_BY_DIGEST>": "ghcr.io/example/exampleservice",
    },
    install=("npm ci --ignore-scripts --no-audit --no-fund",),
    relock=("npm install --ignore-scripts --no-audit --no-fund",),
    compile=("npm run typecheck",),
    copies=("check-imports.mjs", ".nvmrc", "Makefile", "release-version.mjs"),
    repeats=Repeats(
        (
            "src/core/clock.ts",
            "src/core/service-error.ts",
            "src/db/pool.ts",
            "src/db/transaction.ts",
            "src/lib/lifecycle/readiness*.ts",
            "src/lib/lifecycle/shutdown*.ts",
            "src/lib/lifecycle/timing*.ts",
            "src/telemetry/logger.ts",
            "src/testutil/fake-clock*.ts",
            "src/testutil/log-capture*.ts",
            "src/testutil/otlp-receiver*.ts",
            "src/testutil/postgres*.ts",
            "src/testutil/shape*.ts",
        ),
        references=("exampleservice", "exampleworker"),
    ),
    generator=Generator(
        "templates/new-project.mjs",
        r"(?m)^  (\w+): \{(?: source: |\n    source: )",
        "node {source} {shape} orders-{shape} {project}",
        install={
            "package": "npm install --ignore-scripts --no-audit --no-fund",
            "*": "npm ci --ignore-scripts --no-audit --no-fund",
        },
    ),
    manifest=Manifest("package.json.txt", "package.json", r'"([^"\s]+)": "([^"\s]*\d+\.\d+\.\d+)"'),
    suite=Suite("npm run test:integration", "package.json", '"test:integration"'),
    tests=UnitTests("npm test", r"^ *FAIL +(.+)$"),
    probe=check_typescript,
)

RUST = Language(
    gate="make verify",
    stages={
        "lock-check": r"cargo metadata --locked",
        "fmt-check": r"cargo fmt --all --check",
        "lint": r"cargo clippy --locked --workspace --all-targets --all-features",
        "test": r"cargo test --locked --workspace --all-features",
        "doc": r"cargo doc --locked",
        "deny": r"CARGO_DENY\) --locked --all-features check$",
        "build": r"cargo build --locked",
    },
    values={
        "<app>": "exampleservice",
        "<org>": "example",
        "<repo>": "exampleservice",
        "<WHAT THE DOMAIN DOES>": "Widget domain rules",
        "<WHAT THE SERVICE DOES>": "Widget service",
    },
    relock=("cargo update --workspace",),
    compile=("cargo clippy --locked --workspace --all-targets",),
    copies=("clippy.toml", "rust-toolchain.toml", ".editorconfig"),
    repeats=Repeats(
        (
            "crates/service/build.rs",
            "crates/service/src/auth/*.rs",
            "crates/service/src/cached_check.rs",
            "crates/service/src/config/[!m]*.rs",
            "crates/service/src/db/fault.rs",
            "crates/service/src/db/pool_metrics.rs",
            "crates/service/src/healthcheck.rs",
            "crates/service/src/main.rs",
            "crates/service/src/probes.rs",
            "crates/service/src/shutdown.rs",
            "crates/service/src/source.rs",
            "crates/service/src/tasks.rs",
            "crates/service/src/telemetry/*.rs",
            "crates/service/tests/it/issuer.rs",
            "crates/service/tests/it/meters.rs",
        ),
        "{reference}",
    ),
    mirrors=("Dockerfile", "Makefile", "deny.toml", ".dockerignore"),
    compare=compare_policy,
    # One tool folder and one build folder serve every package.
    defaults={"TOOLS_DIR": "{domain}/.tools", "CARGO_TARGET_DIR": "{domain}/target"},
    manifest=Manifest(
        "Cargo.toml.txt",
        "Cargo.toml",
        r'(?m)^(?!version|edition|rust-version)([\w-]+) = (?:\{ version = )?"(\d[\d.]*)"',
    ),
    suite=Suite(
        "make test-integration", "crates/service/tests/it/*.rs", "#[sqlx::test", "DATABASE_URL"
    ),
    tests=UnitTests(
        "cargo test --locked --workspace --all-features",
        r"^test (.+) \.\.\. FAILED",
        prepare=("cargo test --locked --workspace --all-features --no-run",),
    ),
    probe=check_rust,
)

GODOT = Language(
    gate="./verify.sh",
    starter="reference/examplegame",
    stages={
        "format": r"gdformat --check",
        "lint": r"gdlint",
        "import": r"--headless --import",
        "scripts": r"check_scripts\.gd",
        "balance": r"generate_balance\.gd -- --check",
        "test": r"run_gut",
        "full_disk": r"run_gut small_files",
        "export": r"--export-release",
        "boot": r"--headless --quit",
    },
    tests=UnitTests("./verify.sh test", r"^- (test_\S+)", prepare=("./verify.sh import",)),
    probe=check_godot,
)

LANGUAGES: Mapping[str, Language] = {
    "golang": GO,
    "python": PYTHON,
    "csharp": CSHARP,
    "typescript": TYPESCRIPT,
    "rust": RUST,
    "godot": GODOT,
}
