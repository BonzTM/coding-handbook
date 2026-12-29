<!-- Fill each <placeholder> and delete what does not apply. Then delete this comment. -->

# <app>

<One sentence: what it does and who uses it.>

- **Shape:** <HTTP service, gRPC service, worker, CLI or library>
- **Module:** `github.com/org/repo`
- **Go version:** see `go.mod`
- **Owner:** <person or team>
- **Runbook:** [docs/runbook.md](docs/runbook.md)

## Run

```bash
cp .env.example .env
make run
```

`docker compose up --build --wait` starts the same process with its dependencies.

## Verify

```bash
make verify        # the full gate, without a database
make integration   # the tests that need TEST_DATABASE_URL
```

## Configuration

Every setting is an environment variable. `.env.example` lists each key with its default. The process stops at the start when a required key is absent or a value is not valid.

## Architecture

<Two or three sentences: the path of one request or message, and the systems that it touches.>

`cmd/` wires the process. `internal/core` holds the domain and imports no transport or driver. [AGENTS.md](AGENTS.md) says where each kind of change belongs. [decisions/](decisions/) records why.

## Deploy

- **Artifact:** <image digest, binary or module tag>
- **Release:** push a tag `vMAJOR.MINOR.PATCH` on a commit of `main`.
- **Roll back:** <deploy the previous digest; say how>
