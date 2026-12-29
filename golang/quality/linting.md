# Linting

What the linter checks, why, and how to change it.

## Default Approach

`golangci-lint` runs all linters and formatters with one [configuration](../templates/.golangci.yml). `tools/go.mod` pins its version, so everyone gets the same result. Do not install it globally.

```bash
make fmt             # format
make lint            # report defects
make boundary-check  # prove that the boundary rule works
```

`make fmt-check` is a separate stage of the gate. A lint failure is therefore always a defect.

### Why These Linters

| Group | Linters | Defect |
|---|---|---|
| correctness | `govet`, `staticcheck`, `ineffassign`, `unused`, `unconvert`, `unparam`, `wastedassign`, `exhaustive` | code that compiles and does something else |
| errors and logs | `errcheck`, `errorlint`, `nilerr`, `nilnesserr`, `sloglint` | a lost error, a comparison that wrapping breaks, a malformed log call |
| resources | `bodyclose`, `rowserrcheck`, `sqlclosecheck`, `noctx`, `fatcontext`, `spancheck` | a leaked connection, a call without a deadline |
| security | `gosec` | weak cryptography, injection, unsafe files |
| boundaries | `depguard` | an import that breaks the [dependency direction](../foundations/package-design.md) |
| idiom | `revive`, `gocritic`, `modernize`, `perfsprint`, `usestdlibvars`, `copyloopvar`, `intrange`, `prealloc`, `recvcheck`, `gochecknoinits`, `misspell`, `protogetter`, `testifylint` | old patterns and surprises for a reader |
| tests | `usetesting`, `thelper`, `tparallel` | a leaked resource, a wrong failure line |
| suppression | `nolintlint` | an exception without a reason |

### Import Boundaries

`depguard` enforces the package map. `internal/core` can import only the standard library, without `net/http` and `database/sql`. Only `internal/db` imports a driver. [ADR 0002](../decisions/0002-enforce-import-boundaries.md) has the reasons.

A rule with a typing error matches nothing and reports nothing. So `internal/core/boundary_probe.go` breaks the rule behind a build tag, and `make boundary-check` fails when the linter accepts it.

When you add a package with its own boundary, add a rule and extend the probe.

### Not Enabled

| Linter | Reason |
|---|---|
| `wrapcheck` | It demands a wrap at each return. We wrap where it adds information. |
| `contextcheck` | It rejects a detached context, which a shutdown needs. |
| `paralleltest` | Not every test can run in parallel. |
| `nilnil`, `mnd`, `gochecknoglobals`, `exhaustruct`, `wsl`, `nlreturn`, `varnamelen` | Most findings are not defects. |

### Suppress A Finding

```go
data, err := os.ReadFile(path) //nolint:gosec // the operator sets the path in the configuration
```

Name the linter and give the reason, on the line of the finding. If the same false finding appears in several files, change the configuration.

### Change The Configuration

1. Change [the template](../templates/.golangci.yml).
2. Copy it to the three references. Only the module path differs.
3. Change the table above.
4. Run `./verify golang` in the handbook root.

## Common Mistakes And Forbidden Patterns

- A `//nolint` to pass the gate.
- An exclusion of all test files.
- A new linter that reports style and no defects. People then ignore the other findings.

## Verification And Proof

`make lint` and `make boundary-check` exit 0. For a new rule, add a line that breaks it, and confirm that the linter reports it.
