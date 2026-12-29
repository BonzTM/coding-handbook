# Recipe: Add CLI Command

Use this for a command line tool, or an operator command in a service image.

## Files To Touch

- `src/<app>/cli.py`, from [the template](../templates/src-app-cli.py.txt)
- `[project.scripts]` in `pyproject.toml`
- `tests/unit/test_cli.py` and the README

## Steps

1. Declare the parser in `build_parser()`. `argparse` is enough for most tools. Typer or Click needs an ADR.
2. Put the work in a function of `core` that returns a value.
3. Write results to standard output and diagnostics to standard error.
4. Exit with 0 for success, 1 for a failure and 2 for wrong usage. `argparse` uses 2 itself.
5. Read a secret from the environment or a file. Never take it as an argument.
6. Give a destructive command a `--dry-run`, and require an explicit flag to act.

## Invariants To Preserve

- `main(arguments)` takes its arguments, so that a test can call it.
- Parsing and exit codes stay out of `core`.
- A subprocess uses an argument list, a timeout and `check=True`. Never `shell=True`.

## Proof

```bash
uv run pytest tests/unit/test_cli.py
uv build && uv run --isolated --no-project --with dist/*.whl <command> --help
```

Test one success, one failure and one usage error.
