# 0002. Track current stable versions

- Status: accepted
- Date: 2026-12-29

## Context

The handbook pinned runtimes and tools in June to August 2026. By December the pinned Go, Node.js and Python releases lacked security fixes, and one linter pin crashed on the current Go release. Nothing at the repository root reported this.

## Decision

- Use the newest stable release of each runtime, tool and library. Never use a beta or release candidate as a default.
- For Node.js, use the newest line with LTS status.
- If a newest release does not work with a required tool, pin the newest one that does. Record the reason next to the pin.
- State each exact version in one home: a manifest, lockfile, Dockerfile or tool file. Prose links to that file. Prose names a version only to explain a feature, for example "Go 1.24 added `omitzero`".
- Automated update pull requests move the pins. A scheduled gate finds advisories and breakage between changes.

## Alternatives

- **Long-term support releases only.** Rejected as a general rule. For .NET, Microsoft lists the same end date, 2028-11-14, for version 10 (LTS) and version 11 (STS), so the LTS line gives no more support time.
- **Manual reviews.** Rejected. One of them found six months of drift.

## Consequences

- Defaults change more often. Consuming projects pin a handbook ref and move when they choose. See [Point A Project At This Handbook](../README.md#point-a-project-at-this-handbook).
- A `.0` release can be the default, for example PostgreSQL 19.0 for development and tests. A project that runs it in production makes its own decision about the major version.
