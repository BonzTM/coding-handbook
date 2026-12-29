# Recipe: Add CLI Command

Use this when a command-line tool gets a command or a flag. Example: [cmd-cli-main.go.txt](../templates/cmd-cli-main.go.txt).

## Files To Touch

- `cmd/<app>/`
- `internal/core/` for the work itself
- the tests of `run`
- `README.md` and `CHANGELOG.md`

## Steps

1. Use the `flag` package. Move to `cobra` when you need nested commands or shell completion.
2. Add the command to the `switch` in `run`. Give it its own `flag.FlagSet` when it has flags.
3. Check the arguments, and return `errUsage` for a wrong one.
4. Call `internal/core`. The command only reads input and writes output.
5. Write the result to `stdout`, and messages to `stderr`.

## Invariants

- Exit codes: 0 success, 1 failure, 2 incorrect usage.
- `run` takes the arguments and the writers, so a test needs no process.
- A flag wins over an environment variable, and the variable wins over the default. The help text states this order.
- No secret as a flag. Read it from the environment, a file or `stdin`.
- `SIGINT` cancels the context, and a second one ends the process.
- The output for programs has a stable form, such as `-json`. Text for people can change.

## Proof

- Tests of `run`: success, failure, wrong usage and `-h`.
- Run the built binary: `go build -o /tmp/app ./cmd/<app> && /tmp/app -version | cat`.
