# Dependency Upgrade Checklist

For a new Go release, a major version, or a group of updates. For one module, use [bump-dependency.md](../recipes/bump-dependency.md).

## Before

- [ ] The target is a stable release, and it is some days old. A security fix does not wait.
- [ ] You read the release notes, also of the versions between.
- [ ] The new license and the new maintainer are acceptable.

## Change

- [ ] A Go release changes `go.mod`, `tools/go.mod` and the Dockerfile together. It has its own pull request.
- [ ] A major version has its own pull request.
- [ ] Generated code is rebuilt.
- [ ] A workaround that the new version makes unnecessary is gone.

## Verification

- [ ] `make verify` and `make integration` pass.
- [ ] `docker compose up --build --wait` passes, and the process stops within its budget.
- [ ] For a new database version, a copy of the real data was migrated and the time was measured.
- [ ] The diff of `go.mod` has no surprise.
