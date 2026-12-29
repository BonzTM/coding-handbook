# Release Checklist

Release gate for packages and service images. The [release workflow](../templates/github-workflows-release.yml) automates most of it.

## Source And CI

- [ ] Release commit is protected and `make verify` passed with committed `pyproject.toml` and `uv.lock`.
- [ ] Docker integration job ran `make test-integration` against real required dependencies with no unexpected skip.
- [ ] `make audit` and the image scan are clean, or each exception has an owner and an end date.
- [ ] Migrations, compatibility, config, ports, timeouts, contracts, replay/DLQ, and operator steps are documented.
- [ ] `CHANGELOG.md` moved `Unreleased` content into `[X.Y.Z] - YYYY-MM-DD` and opened a fresh `Unreleased`.

## Artifact Quality

- [ ] Static `[project].version`, `v<version>` tag, changelog, wheel/sdist metadata, image labels, and startup version agree.
- [ ] Library build uses `uv build --no-sources`; wheel is built through the sdist and both contents were reviewed.
- [ ] Wheel installs in an isolated environment; import, `[project.scripts]`, `py.typed`, licenses, and package data are correct.
- [ ] The release job recorded the image digest, its SBOM, its provenance and a clean scan.
- [ ] Artifact/image scans contain no source secrets, `.env`, caches, tests, local paths, credentials, or unexpected native/runtime packages.
- [ ] Registry publication uses protected least-privilege identity; PyPI libraries use Trusted Publishing by default.

## Deploy Safety

- [ ] The CI `container` job passed, and the drain test passed on this commit.
- [ ] Alembic migration runs as one explicit pre-deploy step and has expand/contract plus rollback/forward-recovery evidence.
- [ ] API/event/library changes have compatibility, deprecation, replay, and consumer notification plans.
- [ ] Prior known-good package/image remains addressable by immutable version/digest and rollback commands are current.
- [ ] Release notes identify every operator-visible change and link the rollout/runbook steps.

## Verification

```bash
make verify
make test-integration
uv build --no-sources
uv run --with ./dist/<wheel> --no-project -- python -c "import <package>"
```

- [ ] Published registry artifact was fetched by version/digest and independently installed or started.
- [ ] Recorded hashes/digests, provenance, release notes, and tag point to the same reviewed commit.
