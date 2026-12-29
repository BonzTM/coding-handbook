# Recipe: Add CLI Command

Use this when you add a command, an option or a flag.

WARNING: Take no secret as an argument. Other users can read it in the process list. Read it from the environment or a file.

## Files To Touch

- `src/cli/<name>.ts` for the arguments and the output, and its test
- a use case under `src/core/`; `src/main.ts` for argv, signals and the exit code
- configuration, `--help`, README and shell completion

## Steps

1. Define the syntax, the defaults, the precedence, the output format and the exit codes.
2. Parse argv as untrusted input. Reject an unknown option and a partial number such as `12abc`. `parseArgs` from `node:util` does the first part.
3. Call one use case. Parsing and formatting stay in the CLI adapter.
4. On `SIGINT`, abort the work and release files, processes, pools and telemetry within a bound.
5. Write results to stdout and diagnostics to stderr.
6. Bound files, output, pages, concurrency, retries and time.
7. Update `--help`, the README examples and the compatibility notes together.

```bash
npm test -- src/cli/<name>.test.ts
npm run build
node dist/main.js <name> --help
```

## Invariants To Preserve

- Invalid input fails before any external work.
- Exit codes and machine-readable output are a contract. No log line mixes with that output.
- A subprocess gets an argument array, never a shell.

## Proof

- Parser tests cover help, an unknown flag, a missing and an invalid value, and the precedence.
- A smoke test of the built file checks stdout, stderr, the exit code, a signal and an argument with shell syntax.
- The examples in the help work when you paste them, and contain no real value.
- `npm run verify` is green.
