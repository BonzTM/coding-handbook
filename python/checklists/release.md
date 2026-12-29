# Release Checklist

Gate for a package or a service image. The [release workflow](../templates/github-workflows-release.yml) automates most of it.

## Source

- [ ] The commit is on the protected branch, and all CI jobs passed, including `integration` and `container`.
- [ ] `make audit` and the image scan are clean, or each exception has an owner and an end date.
- [ ] `CHANGELOG.md` has a `[X.Y.Z] - YYYY-MM-DD` section and a new empty `Unreleased`.
- [ ] The notes name every change of migrations, settings, ports, limits, contracts, dead letters and operator steps.
- [ ] `[project].version`, the tag `v<version>` and the changelog agree.

## Library

- [ ] `uv build --no-sources` built the wheel from the sdist. Both contain the license, `py.typed` and the package, and no tests, secrets or local paths.
- [ ] The wheel installs in an empty environment, imports, and runs its commands.
- [ ] Trusted Publishing published it. No long-lived token exists.

## Service

- [ ] The release job recorded the image digest, its SBOM, its provenance and a clean scan.
- [ ] The image contains no `.env`, tests, credentials or unexpected packages.
- [ ] The migration Job runs before the Deployment, and the previous version works on the new schema.
- [ ] The previous digest still exists, and the rollback command is current.
- [ ] Consumers know about a deprecation, a new contract or a replay.

## Verification

```bash
make verify
make test-integration
```

- [ ] The published package or image was fetched by version or digest, and it installed or started.
- [ ] The digest, the provenance, the notes and the tag point to one commit.
