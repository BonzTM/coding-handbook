# CI And Release

Reproducible verification, dependency automation, artifact, changelog, and rollback rules.

## Default Approach

Run one lockfile-honest canonical gate locally and in CI, then release the exact verified artifact.

### Canonical Gate

`npm run verify` is the project contract. It runs the format check, lint, type check, tests, audit and build in that order, and it stops at the first failure. Run `npm ci` before it.

`npm run test:integration` is a separate required job. It builds first, then tests `dist/` as a process against a real PostgreSQL in Docker.

Copy [the CI workflow](../templates/github-workflows-ci.yml). Its third job starts the container and calls the probes.

### CI Environment

- `setup-node` reads `.nvmrc`. Pin every action to a full commit SHA with a version comment.
- Grant each job the least permission. Give it a timeout and a concurrency group.
- Cache npm downloads in CI. Do not use a cache in a release job, because another job could write to it.

### Dependency Automation

Copy [dependabot.yml](../templates/dependabot.yml). It waits three days for a new version, like `.npmrc`. It groups packages that must move together.

Each update gets the same gate and review as other changes: manifest, lockfile, install scripts, license, advisories and changelog.

### Release Versioning

Applications tag immutable releases and images with a semantic version or organization-approved release identifier plus source revision. Published libraries follow semantic versioning; incompatible exports, declarations, runtime behavior, or supported-platform changes require a major version.

### Changelog And Release Notes

Maintain `CHANGELOG.md` in [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) form with `Unreleased`, then `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, and `Security` sections as applicable.

Operator-visible changes require entries: configuration, secrets/rotation, ports, migrations, resource requirements, contracts, message replay, timeouts, defaults, and manual steps. Breaking changes include consumer migration and compatibility window.

### Release Pipeline

The [operations contract](../../platform/operations.md#release-evidence) owns the evidence. Copy [the release workflow](../templates/github-workflows-release.yml).

- **Image:** build once, push by digest, scan, attest, then add the version tag. A failed scan leaves no tag.
- **Package:** inspect `npm pack` and install the tarball in a clean consumer. Then publish as [security.md](security.md#dependencies) describes.

### Rollback And Recovery

Every release identifies the prior artifact digest and compatibility of config, database schema, messages, caches, and external effects. Prefer rollback of code or forward repair according to the migration plan; never assume a destructive down migration is safe.

After rollback, verify SLO symptoms, data consistency, queue/backlog, migrations, and version identity. Record incident and follow-up when release automation or gates failed to prevent impact.

### Release Security

The publish job runs in a protected environment. A pull request from a fork never reaches it.

An urgent fix keeps the gate and the evidence. Publish the advisory after the fixed version is available.

## Common Mistakes And Forbidden Patterns

- `npm install` in CI, missing lockfile, or dependency state rewritten during verification.
- Separate CI commands drifting from `npm run verify` or a Makefile duplicating policy.
- Tests passing while the built artifact is never started.
- Integration tests skipped indefinitely because the unit suite is green.
- Floating actions, Node, database, or base image versions.
- Dependency bot changes merged without lockfile and advisory review.
- Environment-specific rebuilds, mutable tags, or release from an unverified commit.
- Operator-visible changes missing from changelog and rollback plan.
- Publishing credentials exposed to untrusted pull requests.

## Verification And Proof

- A clean checkout on the pinned Node passes the gate and the integration job.
- Cache deletion does not change generated output, tests, build, or packed library contents.
- Release artifact digest maps to source revision, lockfile, build metadata, provenance, and scan result.
- Library tarball installs and runs from a clean consumer fixture before publish.
- Changelog covers every operator-visible and breaking change.
- Rollback drill or staged proof covers artifact, configuration, schema, messages, caches, and validation of recovery.

Related: [deployment.md](deployment.md), [security.md](security.md), and [../foundations/git-workflow.md](../foundations/git-workflow.md).
