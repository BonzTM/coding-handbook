# Linting

Formatting, lint, type and import policy.

## Default Approach

The committed [pyproject.toml](../templates/pyproject.toml) is the policy. This page explains it.

### Tools

| Tool | Owns | Target |
|---|---|---|
| Ruff | format and lint | `make format`, `make format-check`, `make lint` |
| mypy | types | `make types` |
| Import Linter | dependency direction between packages | `make imports` |

Do not add Black, isort, Flake8 or a second type gate. An editor can use another language server. ty and Pyrefly are stable, but ty has no strict mode, and mypy is the checker that the stubs of our dependencies target. A change needs an ADR.

### Ruff

The template selects these families.

| Selector | Reason |
|---|---|
| `E`, `W`, `F` | syntax, unused and undefined names |
| `I`, `TID` | import order and relative imports |
| `UP`, `FURB` | current idioms for the Python floor |
| `B`, `PIE`, `RUF`, `PL` | likely defects |
| `ASYNC` | blocking calls and wrong timeouts in asynchronous code |
| `S` | common security defects |
| `DTZ` | naive datetimes |
| `TRY`, `RET` | exception and return structure |
| `SIM`, `C4`, `PERF`, `ISC` | needless complexity and waste |
| `N`, `A` | names |
| `PT` | pytest style |
| `T20` | no `print()` |

- The selection is explicit, so a change of Ruff's defaults has no effect.
- Ruff reads the target version from `requires-python`.
- `known-third-party = ["alembic"]` is necessary, because the migration directory has the same name as the package.

Do not select all rules. Families such as `PL`, `TRY` and `S` contain rules that conflict with this handbook. The template lists each excluded rule. A change of the selection updates the template, the reference and this table together. Review a preview rule before you enable it.

Apply safe fixes with `uv run ruff check --fix .` and read the diff. CI never changes a file.

### mypy

`strict = true` plus `warn_unreachable` and `disallow_any_unimported`. The migration directory is checked too. The strict set can change with a release, so read `mypy --help` when you upgrade. Do not set a global `ignore_missing_imports`. Add a stub package or a narrow adapter.

A generic class from a library without type information can hide an error. When you replace a library, run the code. mypy accepted the wrong OpenTelemetry class for `httpx2`, and the service failed at start.

### Import Linter

- `core` imports no adapter.
- Adapters do not import each other. `main.py` connects them.
- A contract names only packages that exist. When you add a package, add it to both contracts.

A violation is a design problem. Move the port into `core`, or pass a function from `main.py`.

### Suppressions

- Name the exact rule and give the reason on the line: `# noqa: A002 -- wire name`, `# type: ignore[call-arg]`.
- A per-file ignore names a rule, not a family, with a comment. Tests may ignore `S101`, because `assert` is their purpose. Production code gets no broad exception.
- Generated code gets only the exclusions that its generator needs. See [gRPC services](../services/grpc-services.md#tool-settings).
- The same suppression in many places is a design or policy problem.
- `warn_unused_ignores` and `RUF100` find stale suppressions.

## Common Mistakes And Forbidden Patterns

- A bare `# noqa` or `# type: ignore`.
- A local import or `TYPE_CHECKING` that hides a cycle.
- CI that rewrites files.
- A rule that is disabled to accept an upgrade.

## Verification And Proof

```bash
make format-check lint imports types
```

The handbook gate also adds a forbidden import to `core` and requires a failure.

Related: [typing discipline](../foundations/typing-discipline.md), [package design](../foundations/package-design.md).
