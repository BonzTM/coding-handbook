<!-- Fill each <placeholder> and delete what does not apply. Then delete this comment. -->

# <app>

<One sentence: what it does and who uses it.>

- **Shape:** <HTTP service, gRPC service, worker, command line tool or library>
- **Listens on:** <HTTP 8080, gRPC 9090, or nothing>
- **Depends on:** <PostgreSQL, a broker, other services>
- **Owner:** <person or team>
- **Runbook:** [docs/runbook.md](docs/runbook.md)

## Run

```bash
make run        # local mode with no external dependency
```

`docker compose up --build --wait` starts the same binary with its database.

## Verify

```bash
make verify             # the full gate, without a database
make test-integration   # needs DATABASE_URL for a disposable PostgreSQL server
```

## Configuration

`<binary> --help` lists every setting with its default and its variable. `.env.example` has the same keys. A flag overrides the variable. The program refuses to start when a value is missing or invalid. `<binary> check-config` validates an environment without starting the service.

## Architecture

<Two or three sentences: the path of one request or message, and the systems that it touches.>

`crates/core` holds the domain rules and does no I/O. `crates/service` holds the adapters, the configuration, and the binary. `api/` holds the published contracts. [AGENTS.md](AGENTS.md) says where each kind of change belongs. [decisions/](decisions/) records why.

## Deploy

- **Artifact:** <image digest, binary or crate>
- **Migrations:** `<binary> migrate` runs as a job before the rollout.
- **Release:** push a tag `vMAJOR.MINOR.PATCH` on a commit of `main`.
- **Roll back:** <deploy the previous digest; say how>
