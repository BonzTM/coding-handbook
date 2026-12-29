# Release Checklist

Release checklist for Rust services, tools, and crates.

## Source

- [ ] The version in `Cargo.toml`, the changelog heading, and the tag agree.
- [ ] CI passed on the release commit, including the integration job.
- [ ] `make deny` passed today. An advisory may be newer than the last run.
- [ ] Changes to configuration, migrations, limits, and contracts are in the changelog.

## Artifact

- [ ] CI built the artifact from the tag. The digest has an SBOM and a provenance attestation, and the scan found nothing that blocks.
- [ ] `<binary> --version` prints the version and commit.
- [ ] The image runs as a non-root user and contains no shell.
- [ ] For a crate, `cargo semver-checks` agrees with the version, and `make msrv` passed.
- [ ] For a crate, `cargo package --list` shows only intended files.

## Deployment

- [ ] `<binary> check-config` accepts the target environment's settings.
- [ ] The migration job works with the running version.
- [ ] Startup, readiness, and shutdown were tested on this artifact.
- [ ] The rollback image is known and works with the new schema.
- [ ] For events, mixed versions of producers and consumers are safe.

## Verification

```bash
make verify
git describe --exact-match --tags
<binary> --version
```
