# Recipe: Bump Dependency

Use this for an update that the bot did not make, or to review one that it made. Checklist for a large one: [dependency-upgrade.md](../checklists/dependency-upgrade.md).

## Files To Touch

- `go.mod` and `go.sum`, or `tools/go.mod` and `tools/go.sum`
- for Go itself: the `go` line of both files and the tag of the Dockerfile, together
- generated code
- the code that a breaking change touches

## Steps

1. Read the release notes between the two versions. Look for removed names, new defaults and a higher Go version.
2. Update one module:

   ```bash
   go get github.com/jackc/pgx/v5@v5.14.1
   go get -modfile=tools/go.mod -tool github.com/sqlc-dev/sqlc/cmd/sqlc@v1.32.0
   go mod tidy
   ```

3. Read the diff of `go.mod`. Ask why each indirect module changed.
4. Run `make gen`. Read the diff of the generated code.
5. For a security fix, confirm that `make vuln` no longer reports it. If you cannot update, record the reason and the date of the next look.

## Invariants

- Stable releases only. A release candidate needs an ADR.
- A major version is its own change.
- No `replace` directive.

## Proof

- `make verify`, and `make integration` for a driver or a broker client.
- The process starts and stops with the new version. A telemetry library can fail only at the start.
