# Project Setup

The layout, module and tool rules of a new repository.

## Default Approach

Create the project with [one command](../templates/README.md#create-a-project). Then follow [checklists/new-project.md](../checklists/new-project.md). Do not assemble a project by hand from this page.

### Layout

```text
cmd/<app>/          modes, wiring and exit code
api/                published contracts: OpenAPI, protobuf, event schemas
internal/core/      domain rules and the interfaces that they need
internal/api/http/  or grpc/: transport adapter
internal/auth/      token validation
internal/db/        SQL, migrations, transactions
internal/broker/    broker adapter
internal/client/    adapters for external services
internal/config/    settings
internal/runtime/   start, drain and shutdown order
internal/telemetry/ logs, metrics, traces, readiness
internal/testutil/  helpers for tests only
tools/              module of the development tools
```

- `cmd/` and `internal/` come from the [official layout](https://go.dev/doc/modules/layout). The names below them are the convention of this handbook.
- Add a package when it has content. An empty package is noise.
- Use `pkg/` only for a public library surface.
- In a repository with several services, this layout applies to each `services/<name>/`. See the [suite contract](../../platform/suite.md).

### Module

- Use one application module. Its path is the repository path.
- The `go` line names the current patch release of the current Go release. Do not add a `toolchain` line. The `go` line already names an exact release, so everyone builds with that release or a newer one. A second line can only disagree. Update the `go` line, `tools/go.mod` and the Dockerfile in one change.
- Go supports the two newest major releases. Move to a new major release before the old one leaves support.
- A library names the oldest Go release that it supports, because its users inherit the value.
- Do not commit a `replace` directive.

### Tools

`tools/go.mod` pins the development tools. The Makefile runs them with `go tool -modfile=tools/go.mod <name>`. A tool upgrade therefore cannot change a dependency of the application. See [ADR 0001](../decisions/0001-separate-tools-module.md).

```bash
go get -modfile=tools/go.mod -tool github.com/sqlc-dev/sqlc/cmd/sqlc@latest
```

Code generators whose output links to a runtime library, such as `protoc-gen-go`, stay in the application module. Their version must match the library.

### Build

- Build without cgo. A cgo dependency needs an ADR, because it prevents a static image and simple cross-compilation. The race detector needs a C compiler on the development machine only.
- Use `-trimpath` for a release build.
- Add `default.pgo` only with a representative production profile and a measured gain.

### License

- Every repository has a `LICENSE` file. The owner chooses it.
- Add SPDX headers only when a policy requires them. Then check them in the gate.
- Check the license of each new dependency against the way that you ship.

## Common Mistakes And Forbidden Patterns

- A second application module without a separate release cycle.
- A `pkg/` or `utils/` directory that collects unrelated code.
- Tools in the application `go.mod`.
- A script that needs a tool which the repository does not name.

## Verification And Proof

`make verify` passes in a new clone, and `git status` is clean after it.
