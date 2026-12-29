<!--
TEMPLATE -> repo root README.md
Fill in every <PLACEHOLDER>. Delete sections that do not apply.
-->

# <project-name>

<One sentence: what it does and who uses it.>

## Project Shape

- **Shape**: <HTTP service | gRPC service | worker | command line tool | library>
- **Listens on**: <HTTP :8080 | gRPC :9090 and probes :8080 | nothing>
- **Depends on**: <PostgreSQL, a broker, other services>
- **Toolchain**: pinned in `rust-toolchain.toml`; `rustup` installs it on first use

## Quickstart

```bash
git clone https://github.com/<org>/<repo>.git
cd <repo>
make verify     # lock file, format, lints, tests, docs, dependency policy, build
make run        # local mode with no external dependency
```

## Configuration

Run `<binary> --help` for every setting, its default, and its environment variable. `.env.example` lists the same keys. A flag overrides the variable. The program refuses to start when a value is missing or invalid.

| Key | Required | Secret | Meaning |
|---|---|---|---|
| `DATABASE_URL` | yes | yes | PostgreSQL URL; use `sslmode=verify-full` in production |
| `AUTH_ISSUER`, `AUTH_AUDIENCE`, `AUTH_JWKS_URL` | yes | no | token verification |
| `<KEY>` | <yes/no> | <yes/no> | <what it controls> |

`<binary> check-config` validates an environment without starting the service.

## Architecture

<Two or three sentences: how a request or event flows, and what it crosses.>

- `crates/core`: domain rules and the traits they need. No I/O.
- `crates/service`: adapters, configuration, and the binary.
- `api/`: published contracts, if any.

Rules for changing the code: [AGENTS.md](AGENTS.md). Decisions and their reasons: [decisions/](decisions/).

## Testing

```bash
make test       # needs nothing external
make test-db    # needs DATABASE_URL for a disposable PostgreSQL server
make cover      # needs cargo-llvm-cov
```

## Deploy

- **Artifact**: <container image | binary | crate>
- **Migrations**: `<binary> migrate` runs as a job before the rollout.
- **Release**: tag `v<major>.<minor>.<patch>`.
- **Health**: `/livez`, `/readyz`, `/metrics`.
- **Rollback**: deploy the previous image. <Say when that is not safe.>

## Ownership And Support

- **Owners**: [CODEOWNERS](.github/CODEOWNERS)
- **Contact**: <team, channel, or alias>
- **On call**: <runbook link and pager, or "best effort">
