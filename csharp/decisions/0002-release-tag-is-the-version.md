# 0002. The release tag is the only version

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The handbook named MinVer as the default for versions. No template pinned it and no reference used it. MinVer reads Git tags, and the Docker build has no Git history. The workflow therefore had to compute the version anyway. In a suite, each service also has its own tag prefix.

## Decision

The release workflow takes the version from the tag, removes the prefix and passes it to the build as `Version`. No package computes it, and no file repeats it.

## Consequences

### Good

- An image, a package and an assembly get their version in the same way.
- A project has one dependency less.

### Bad

- A local build has the version `0.0.0-dev` or `1.0.0`. It does not show the distance to the last tag. The commit in the informational version identifies it.

### Neutral

- A project that needs versions of untagged builds can add MinVer with an ADR.

## Alternatives Considered

- **MinVer everywhere.** Rejected. It does not work inside the image build, so two mechanisms would exist.
- **A version in `Directory.Build.props`.** Rejected. It can differ from the tag.
