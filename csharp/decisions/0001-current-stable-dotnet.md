# 0001. Use the current stable .NET release

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The handbook allowed only LTS releases. An STS release needed an ADR in each project.

Microsoft ends support for .NET 10 (LTS) and .NET 11 (STS) on the same day, 2028-11-14 ([release index](https://builds.dotnet.microsoft.com/dotnet/release-metadata/releases-index.json)). Its policy says that LTS and STS releases "differ only by support duration" ([release policy](https://github.com/dotnet/core/blob/main/release-policies.md)). The LTS rule therefore gave no extra support time, and it kept a `BackgroundService` shutdown defect that .NET 11 fixed.

[Platform decision 0002](../../platform/decisions/0002-current-stable-versions.md) sets the same rule for every language.

## Decision

We use the current stable .NET release and the C# version that its SDK selects. We move to a new major within one quarter of its release. We never use a preview or a release candidate.

PostgreSQL follows the same rule for development, tests and CI. The image tag lives in `docker-compose.yml`, the CI workflow and the test fixture.

## Consequences

### Good

- Fixes and new analyzers arrive without a wait for the next LTS release.
- One rule covers every language in a suite.

### Bad

- An STS release has two years of support. The next migration is due before 2028-11-14.
- .NET 11 needs an x86-64-v2 CPU. See [deployment.md](../operations/deployment.md#cpu-requirement).
- PostgreSQL 19.0 is a `.0` release. No Npgsql page that I checked names version 19, so formal support is not confirmed. The [compatibility page](https://www.npgsql.org/doc/compatibility.html) says "We aim to be compatible with all currently supported PostgreSQL versions". The CI of the [driver](https://github.com/npgsql/npgsql/blob/main/.github/workflows/build.yml) and the [EF Core provider](https://github.com/npgsql/efcore.pg/blob/main/.github/workflows/build.yml) includes version 19. The integration suites of the references pass on it. A project that needs a stated guarantee uses an older supported version and records an ADR.

### Neutral

- Read the breaking changes for [.NET](https://learn.microsoft.com/dotnet/core/compatibility/11), [ASP.NET Core](https://learn.microsoft.com/aspnet/core/breaking-changes/11/overview), [EF Core](https://learn.microsoft.com/ef/core/what-is-new/ef-core-11.0/breaking-changes) and the [Npgsql provider](https://www.npgsql.org/efcore/release-notes/11.0.html) before each major move.

## Alternatives Considered

- **LTS only.** Rejected. It gives no more support time today and delays fixes.
- **Each project chooses.** Rejected. Projects would differ, and agents would have to ask.

## Links

- **Supersedes:** the LTS-only rule in [framework-selection.md](framework-selection.md), which had no ADR.
