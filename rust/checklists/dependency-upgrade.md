# Dependency Upgrade Checklist

The regular pass that keeps crates and the toolchain current. For a single update, use [../recipes/bump-dependency.md](../recipes/bump-dependency.md).

## Queue

- [ ] The Dependabot queue was reviewed this week.
- [ ] Minor and patch updates are grouped. Each major version has its own pull request.
- [ ] The toolchain update is alone in its pull request.

## Each Update

- [ ] The changelog was read. For a major version, the migration guide was read too.
- [ ] Every new line in `Cargo.lock` is explained.
- [ ] Related crates moved together: `opentelemetry*`, `tonic*`, `sqlx` with `jiff-sqlx`, `axum` with `tower-http`.
- [ ] `cargo tree --duplicates` shows no second copy of `rustls`, `http`, or `opentelemetry`.
- [ ] `make verify` passed. For a storage or broker crate, `make test-integration` passed.

## Toolchain

- [ ] The pin is at most two releases old.
- [ ] `rust-toolchain.toml`, `rust-version` in applications, and the `Dockerfile` name the same version.
- [ ] New lints were fixed or excluded with a reason.
- [ ] Tool versions in the `Makefile` are current.

## Exceptions

- [ ] Each `ignore` entry in `deny.toml` is still needed.
- [ ] Each crate held back has a reason and a date.

## Verification

```bash
cargo update --dry-run
make verify
```
