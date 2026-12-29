# Recipe: Add Config Key

Use this when a program needs a new setting.

## Files To Touch

- `crates/service/src/config/`
- `.env.example`
- the README and the deployment manifest
- `crates/service/tests/it/cli.rs` if the key is required or secret

## Steps

1. Ask whether it must be configurable. A constant with a comment is better than a setting nobody changes.
2. Add a field to the group it belongs to, with a type that rejects bad values.
3. Write the doc comment as help text for an operator.
4. Set the `env` name, a safe `default_value`, and a parser for durations or ranges.
5. If it is required, take `Option<T>` and check it in `validate`, with an error that names the key.
6. If it is secret, give it no flag. Read it with `secret(environment, "NAME")`, and add it to `after_help`.
7. Pass the value to the code that needs it as an argument.
8. If it relaxes a security rule, call `allow_unsafe`. Only `development` and `test` then accept it.
9. Add the key to `.env.example` with one comment line.

## Invariants

- Only the `config` module reads the environment.
- A bad value stops startup. The error names the flag or the variable.
- The default is safe for production.
- No secret appears in `--help`, `Debug` output, or an error.

## Proof

- A unit test covers the parser at its limits.
- A process test covers a missing required key.
- The list in `--help` equals the list in `.env.example`. The command is in [../foundations/configuration.md](../foundations/configuration.md#documentation).
- `make verify`
