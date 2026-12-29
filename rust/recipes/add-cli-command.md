# Recipe: Add CLI Command

Use this when a program gains a subcommand or a flag.

## Files To Touch

- `src/main.rs` for a tool, or `crates/service/src/config/mod.rs` for a service
- `src/lib.rs` for the behavior
- `tests/cli.rs`
- the README and changelog

## Steps

1. Put the behavior in the library and test it there.
2. Add a variant to the `Command` enum. Its doc comment becomes the help text.
3. Use types that validate: `PathBuf`, `NonZeroU32`, `ValueEnum`. Do not parse strings yourself.
4. Write the command as a function that takes its output as `&mut impl Write`.
5. Send results to standard output and everything else to standard error.
6. Accept `-` or no argument for standard input when the command reads a file.
7. Offer `--format json` when another program may read the output. That output is then a contract.
8. Return an exit code: 0 for success, 1 for a negative result, 2 for a failure or wrong usage.
9. Ask before a destructive action, or require `--yes` when standard input is not a terminal.

## Invariants

- The program reads input as a stream. Its memory use does not grow with the file.
- Output goes through one locked, buffered writer. `println!` locks on each call and panics when the pipe closes.
- A closed output pipe is not an error. The exit code still reports what the program found.
- A failure to print a diagnostic never changes the exit code.
- Names of existing flags and their defaults do not change without a major version.

## Proof

- Tests run the built binary and check the output, the error text, and the exit code.
- `<binary> list big.jsonl | head -1` ends without an error.
- `<binary> <command> --help` reads well.
- `make verify`

Example: [`examplecli`](../reference/examplecli/src/main.rs) and its [tests](../reference/examplecli/tests/cli.rs).
