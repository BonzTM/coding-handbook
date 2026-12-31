# New Project Checklist

Bootstrap checklist for a new Rust repository.

## Before You Start

- [ ] [spec-intake.md](../../platform/process/spec-intake.md) is complete.
- [ ] The shape is chosen: HTTP service, gRPC service, worker, command line tool, or library.

## Repository

- [ ] The matching [reference](../reference/) was copied, and its packages were renamed.
- [ ] The example domain is gone. A search for `widget` finds nothing.
- [ ] `rust-toolchain.toml` names an exact version.
- [ ] `Cargo.lock` is committed.
- [ ] `license` and `LICENSE` are set. `publish = false` is set, unless this is a public crate.
- [ ] Every member has `[lints] workspace = true`.
- [ ] `deny.toml` names the new packages in its `wrappers` rules and lists the targets you ship.
- [ ] `.env.example` matches `--help`.

## Governance

- [ ] README, `AGENTS.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `CODEOWNERS`, and the pull request template come from [../templates/](../templates/README.md).
- [ ] `SECURITY.md` exists for a public crate or an externally reachable service.
- [ ] `docs/runbook.md` exists for a service.

## Runtime

- [ ] The service refuses to start without configuration.
- [ ] Every limit has a value you chose: header, request, body, connections, pool, statement, lock, shutdown.
- [ ] `/livez` and `/readyz` answer. A test collector receives traces and metrics.
- [ ] SIGTERM ends the process with exit code 0, and requests during the drain delay succeed.

## Pipeline

- [ ] CI runs `make verify` on every pull request, and the check is required.
- [ ] A service with a database also runs `make test-integration`.
- [ ] Dependabot is on.
- [ ] A pull request with a deliberate lint error was rejected.
- [ ] The project has the parts of [adoption.md](../../platform/process/adoption.md#the-parts). The [verify skill](../../platform/process/agent-verification.md#the-verify-skill) is complete. Its driver passed from a clean checkout, and it failed when the code was broken on purpose.

## Verification

```bash
make verify
docker compose up --build --wait
docker compose down --volumes
```
