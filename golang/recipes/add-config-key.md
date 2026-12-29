# Recipe: Add Config Key

Use this when the process needs a new setting. Rules: [configuration.md](../foundations/configuration.md). Example: [config.go](../reference/exampleservice/internal/config/config.go).

## Files To Touch

- `internal/config/config.go` and its test
- `.env.example`
- the manifest and `docker-compose.yml`, when the default does not fit there
- `CHANGELOG.md`, when an operator must act

## Steps

1. Use the [shared name](../../platform/operations.md#configuration-names) if there is one.
2. Add a typed field: `time.Duration`, an integer, a boolean or an enum. Read it in `Load`.
3. Choose a default that is right in production. A secret or an address has no default and is required.
4. Validate it, also together with the other keys.
5. Add it to `.env.example` with its default, its unit and one comment.
6. Pass the value to the component that needs it.

## Invariants

- Only `internal/config` reads the environment.
- The error names the key and not the value.
- A value that does not parse stops the start.

## Proof

- A test for the refused value, and for the absent key when it is required.
- `APP_ENV=production go run ./cmd/<app>` without the key names it and exits with 1.
