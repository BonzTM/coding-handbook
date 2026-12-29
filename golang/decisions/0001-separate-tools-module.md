# 0001. Keep Development Tools In Their Own Module

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The handbook recorded the linter, the generators and the vulnerability scanner as `tool` directives in the application `go.mod`. Go then chose one version of each shared dependency for the tools and for the application together.

- The three reference modules listed 257, 285 and 228 indirect dependencies. Their binaries link 43, 31 and 30 modules.
- One reference needed an `exclude` directive only because of a tool.
- The current `buf` requires a release candidate of the protobuf runtime. In the application module, that release candidate would become part of the server.

The golangci-lint project [recommends a separate module](https://golangci-lint.run/docs/welcome/install/local/) for the same reason.

## Decision

We use `tools/go.mod` for the development tools and run them with `go tool -modfile=tools/go.mod`.

`protoc-gen-go` and `protoc-gen-go-grpc` stay in the application module. Their version must match the runtime library that the generated code links.

## Consequences

- **Good:** A tool upgrade cannot change the application. A dependency diff shows only what ships.
- **Good:** The newest tools are usable.
- **Bad:** Two files need updates. Dependabot covers both.
- **Bad:** `-modfile` does not work in a Go workspace, so the Makefile sets `GOWORK=off`.
- **Review when:** Go separates the version selection of tools from the main module.

## Alternatives

- **Tools in the application module:** simple, but it has the problems above.
- **Installed binaries:** the version differs between machines.
