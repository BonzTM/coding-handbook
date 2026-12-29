# examplecli

A small command line tool and the library behind it. It checks and lists widget records stored as JSON lines.

## Run It

```bash
printf '{"id":"w1","name":"One"}\noops\n' | cargo run -q -- check
printf '{"id":"w1","name":"One"}\n' | cargo run -q -- list
```

The first command prints `1 valid, 1 invalid`, names line 2 on standard error, and exits with 1.

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | a record that was read is invalid |
| 2 | wrong usage, or the input or output failed |

## Verify

```bash
make verify
make msrv                # needs rustup
```

## Map

| Path | Responsibility | Rules |
|---|---|---|
| `src/lib.rs` | reads records lazily, with a typed error and a limit on line length | [foundations/ownership-and-api-design.md](../../foundations/ownership-and-api-design.md) |
| `src/main.rs` | arguments, output, exit codes | [recipes/add-cli-command.md](../../recipes/add-cli-command.md) |
| `tests/cli.rs` | runs the built binary | [quality/testing.md](../../quality/testing.md) |

## Design Notes

- **One package, two targets.** The library holds the behavior. Tests and other crates can use it.
- **Memory use is constant.** The iterator holds one line. A line longer than 64 KiB is reported and skipped.
- **Output goes through one buffered writer.** `println!` panics when `head` closes the pipe. This tool stops writing and keeps the exit code of what it read.
- **The library returns `ReadError`. The binary returns `anyhow::Error`.** Callers match on the first. People read the second.
- **`rust-version` is older than the pinned toolchain.** A library promises a minimum, and `make msrv` proves it.

To publish the library, follow [recipes/release-library-version.md](../../recipes/release-library-version.md).
