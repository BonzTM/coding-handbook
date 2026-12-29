"""Exercise the real language tools against isolated invalid inputs."""

import json
import os
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.sax.saxutils import quoteattr

from checks.commands import run


def probe(cwd: Path, command: list[str], failure: str = "", *, source: str = "") -> None:
    result = subprocess.run(  # noqa: S603 -- fixed tool commands and disposable fixture paths
        command,
        cwd=cwd,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        timeout=90,
        check=False,
    )
    passed = result.returncode == 0
    diagnostic = any(failure in line and source in line for line in result.stdout.splitlines())
    if passed != (not failure) or (failure and not diagnostic):
        raise ValueError(f"{command} expected {failure or 'success'}\n{result.stdout[-2000:]}")


def check_graph(service: Path) -> None:
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        config = json.loads((service / "tsconfig.json").read_text())
        config["compilerOptions"]["paths"] = {"@db/*": ["./src/db/*"]}
        (root / "tsconfig.json").write_text(json.dumps(config))
        (root / "package.json").write_text('{"type":"module"}')
        entry = root / "src/core/nested/domain.ts"
        entry.parent.mkdir(parents=True)
        (root / "src/db").mkdir()
        (root / "src/db/pool.ts").write_text('import "../core/nested/domain.js";')
        (root / "src/core/port.ts").write_text("export type Port = string;")
        command = ["node", str(service / "check-imports.mjs")]
        for code, expected in [
            ('import "../port.js"; // import "../../db/pool.js"', ""),
            ('import "../../db/pool.js";', "imports adapter"),
            ('export * from "@db/pool.js";', "imports adapter"),
            ('void import("../../db/pool.js");', "imports adapter"),
            ('import("react");', "imports adapter"),
            ("void import(variable);", "literal module paths"),
        ]:
            entry.write_text(code)
            probe(root, command, expected)
        entry.write_text('import "../port.js";')
        (root / "src/core/port.ts").write_text('import "./nested/domain.js";')
        probe(root, command, "Import cycle")


def check_eslint(source: Path, modules: Path) -> None:
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        (root / "node_modules").symlink_to(modules, target_is_directory=True)
        for file in ("eslint.config.mjs", "tsconfig.json"):
            shutil.copyfile(source / file, root / file)
        entry = root / "src/core/example.ts"
        entry.parent.mkdir(parents=True)
        command = ["node", str(modules / "eslint/bin/eslint.js"), "src/core/example.ts"]
        entry.write_text('export const example = "process.env";')
        probe(root, command)
        entry.write_text('import "pg";\nexport const value = process.env;')
        probe(root, command, "no-restricted-imports")
        entry.write_text("export const value = process.env;")
        probe(root, command, "no-restricted-globals")


def check_typescript(domain: Path) -> None:
    service = domain / "reference/exampleservice"
    check_graph(service)
    check_eslint(service, service / "node_modules")
    check_eslint(domain / "templates", domain / "reference/examplefrontend/node_modules")


def check_csharp(domain: Path) -> None:
    service = domain / "reference/exampleservice"
    with TemporaryDirectory() as scratch:
        fixture = Path(scratch) / "ForbiddenEndpoint.cs"
        fixture.write_text(
            "namespace Orders.Api.Endpoints;\n"
            "internal static class ForbiddenEndpoint { "
            "internal static System.Type Adapter => typeof(Orders.Infrastructure.OrdersInfrastructureExtensions); }"
        )
        targets = Path(scratch) / "Probe.targets"
        targets.write_text(
            f"<Project><Import Project={quoteattr(str(service / 'ApiBoundary.targets'))} />"
            f"<ItemGroup Condition=\"'$(MSBuildProjectName)' == 'Orders.Api'\">"
            f"<Compile Include={quoteattr(str(fixture))} /></ItemGroup></Project>"
        )
        command = [
            "dotnet",
            "build",
            "src/Orders.Api/Orders.Api.csproj",
            "-c",
            "ForbiddenProbe",
            "--no-restore",
            "-warnaserror",
            f"-p:CustomAfterMicrosoftCommonTargets={targets}",
        ]
        probe(service, command, "error CS0234", source="ForbiddenEndpoint.cs")


def check_yaml(root: Path) -> None:
    """Parse every YAML file in the repository. The other gates have no YAML parser."""
    checks = root / "checks"
    command = ["uv", "run", "--no-project", "--with-requirements", str(checks / "requirements.txt")]
    command += ["python", str(checks / "parse_yaml.py")]
    listed = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "*.yml", "*.yaml"],  # noqa: S607 -- use the workstation Git installation
        cwd=root,
        text=True,
        timeout=20,
    )
    probe(root, [*command, *listed.splitlines()])
    with TemporaryDirectory() as scratch:
        file = Path(scratch) / "deployment.yaml"
        for text, failure in (
            ("a: 1\nb: [2]\n", ""),
            ("a: &base {b: 1}\nc:\n  <<: *base\n  b: 2\n", ""),
            ("a: [1\n", "expected"),
            ("a: 1\na: 2\n", "repeated"),
        ):
            file.write_text(text)
            probe(root, [*command, str(file)], failure)


def check_python(domain: Path) -> None:
    check_yaml(domain.parent)
    service = domain / "reference/exampleservice"
    with TemporaryDirectory() as scratch:
        root = Path(scratch)
        shutil.copytree(service / "src/exampleservice", root / "exampleservice")
        shutil.copyfile(service / "pyproject.toml", root / "pyproject.toml")
        command = [str(service / ".venv/bin/lint-imports"), "--no-cache"]
        probe(root, command)
        (root / "exampleservice/core/forbidden.py").write_text("import exampleservice.db\n")
        probe(root, command, "Core does not import adapters BROKEN")


def check_rust(domain: Path) -> None:
    """Break the core crate and its manifest in the ways that the policy must reject."""
    target = os.environ.get("CARGO_TARGET_DIR", str(domain / "target"))
    tools = Path(os.environ.get("TOOLS_DIR", str(domain / ".tools")))
    deny = next(tools.glob("cargo-deny-*/bin/cargo-deny"))
    clippy = ("cargo", "clippy", "--offline", "--package", "exampleservice-core")
    policy = (str(deny), "--offline", "check", "bans")
    clock = "fn read() -> Timestamp {\n    Timestamp::now()\n}\n"
    unused = "\n[target.'cfg(unix)'.dependencies]\nserde.workspace = true\n"
    with TemporaryDirectory() as scratch:
        root = Path(scratch) / "service"
        ignored = shutil.ignore_patterns("target", ".tools")
        shutil.copytree(domain / "reference/exampleservice", root, ignore=ignored)
        source, manifest = (
            root / "crates/core" / name for name in ("src/ambient.rs", "Cargo.toml")
        )
        original = {file: file.read_text() for file in (source, manifest, root / "Cargo.lock")}
        for file, change, failure, command in (
            (source, "", "", clippy),
            (source, "use axum::Router;\n", "unresolved import `axum`", clippy),
            (source, clock, "disallowed method `jiff::Timestamp::now`", clippy),
            (manifest, unused, "unused dependency `serde`", clippy),
            (manifest, "", "", policy),
            (manifest, unused.replace("serde", "axum"), "is explicitly banned", policy),
        ):
            for path, text in original.items():
                path.write_text(text)
            file.write_text(original[file] + change)
            settings = [f"CARGO_TARGET_DIR={target}", "CARGO_BUILD_WARNINGS=deny"]
            probe(root, ["env", *settings, *command], failure)


def check_godot(domain: Path) -> None:
    """Break examplegame in known ways. Then create a new project and build its release files."""
    run(domain / "reference", "./probe_gate.sh")
