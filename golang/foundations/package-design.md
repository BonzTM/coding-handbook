# Package Design

Which package owns what, and which import is allowed.

## Default Approach

### Dependency Direction

| Package | May import from the project |
|---|---|
| `cmd/<app>` | everything |
| `internal/core` | nothing. From the standard library, not `net/http` and not `database/sql`. |
| `internal/api/...` | auth, config, core, telemetry |
| `internal/auth`, `internal/client` | config, core, telemetry |
| `internal/db`, `internal/broker` | config, core, events, messaging, telemetry |
| `internal/messaging` | core, events, telemetry |
| `internal/events` | core |
| `internal/runtime` | config, telemetry |
| `internal/config`, `internal/telemetry` | nothing |

Only `internal/db` imports the database driver and `database/sql`. Only `internal/broker` imports the broker client. Tests are exempt.

The linter enforces each row, and a [probe](../quality/linting.md#import-boundaries) proves each forbidden import. An adapter that knows another adapter cannot change alone.

### Interfaces

- The consumer defines the interface, with the methods that it uses. `core.Store` is in `core` because the use cases call it.
- Keep an interface to about three methods. Split a wider one by its callers.
- Return a concrete type from a constructor.
- Do not write an interface for a type with one implementation and no need for a double.
- One method that owns a whole transaction is better than two methods that a caller must combine correctly. See `Inbox` in [the consumer](../reference/exampleworker/internal/messaging/consumer.go).

### Constructors

- Pass every dependency as an argument, or in a `Deps` struct when there are more than about four.
- Pass a clock and an ID source to code that needs them.
- `main` wires by hand. Do not use a container.
- A type whose zero value is not valid has a constructor and no exported fields.
- Use functional options only in a public library whose options will grow. There, a new option does not break a caller. In an application you change all callers together, and a struct shows every setting in one place.

### Generics

- Use a type parameter for a container or an algorithm that is equal for several types. Use an interface when the behavior differs.
- Write the concrete version first. Generalize at the second use.
- Return a slice. Return an `iter.Seq` only for a stream that does not fit in memory.

### Names And Files

- A package name says what it provides: `auth`, `events`. Names like `util`, `common` and `helpers` say nothing.
- A name reads with its package: `core.Service`, not `core.WidgetService`.
- A file holds one subject. Do not collect all types in `types.go`.
- Export only what another package uses.

### Shared Packages

`internal/runtime`, `internal/telemetry` and `internal/testutil` are equal in all references. Copy them. Each owns one subject:

| Package | Owns |
|---|---|
| `runtime` | start, drain, shutdown order, probes |
| `telemetry` | loggers, OpenTelemetry, readiness |
| `testutil` | a clock, a log buffer and the platform fixtures, for tests only |

Copies stay in each project. A shared library couples the releases of all services. Extract one only when a team owns it and versions it.

## Common Mistakes And Forbidden Patterns

- A transport type in `internal/core`.
- A cyclic dependency that a new `common` package hides.
- Registration or wiring in `init`.
- A dependency in a package variable.

## Verification And Proof

- `make lint` and `make boundary-check` pass.
- `main.go` shows the complete dependency graph.
- `go doc ./internal/core` reads like a list of use cases.
