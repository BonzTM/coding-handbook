# CI And Release

One gate for local work, CI and release.

## Default Approach

[Release evidence](../../platform/operations.md#release-evidence) is a platform rule. The [CI](../templates/github-workflows-ci.yml) and [release](../templates/github-workflows-release.yml) templates implement it.

### The Gate

`make verify` runs these stages in order. CI calls the target and never repeats the commands.

| Stage | Proves |
|---|---|
| `lock-check` | `uv.lock` matches `pyproject.toml` |
| `sync` | the locked environment installs |
| `format-check`, `lint` | Ruff policy |
| `imports` | the dependency direction |
| `types` | strict mypy |
| `test` | the offline suite and the coverage floor |
| `audit` | no known advisory for a locked package |

### CI Jobs

| Job | Keep for |
|---|---|
| `verify` | every project |
| `integration` | a project with a database or broker |
| `container` | a project that ships an image |
| `contract` | a project that publishes HTTP |
| `floor` | a library |

A pull request from a fork gets no secrets. The release jobs do not cache, so that a pull request cannot put a file into a release. `setup-uv` caches downloads, never `.venv`. `setup-uv` reads the uv version from `pyproject.toml`, and uv installs the Python version from `.python-version`.

### Release A Service

1. Finish [the release checklist](../checklists/release.md).
2. Sign a tag on the merged commit: `git tag --sign v<version>`. The attestation covers the image, not the tag. The tag must equal `[project].version`. Protect `v*` tags in the repository settings. In [a suite](../../platform/suite.md), the tag is `<service>/v<version>`. Change the lines with the comment `suite` in the template.
3. The workflow repeats the gate, builds one image with an SBOM and provenance, scans it, signs the attestation, and adds the tag last.
4. Deploy the digest from the job summary to each environment. Never build again.

Check an image before a deploy: `gh attestation verify oci://<image>@<digest> --owner <org>`.

### Release A Library

Follow [release library version](../recipes/release-library-version.md).

### Version And Changelog

- `[project].version` is the only source. A version that comes from Git tags needs an ADR, because it breaks for a shallow clone and for a source archive.
- `CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Every change that an operator or caller sees has an entry in the same pull request: settings, secrets, ports, limits, migrations, contracts, dead-letter behavior and deployment steps.
- Keep the previous image and package, so that a rollback needs no build.

### Updates

Dependabot updates packages, actions, base images and the Compose file every week. An update passes the same gate.

## Common Mistakes And Forbidden Patterns

- A command in the workflow that is not in the `Makefile`.
- `--cov` in pytest's `addopts`. Every narrow test run then fails the coverage floor.
- An action that is pinned by tag.
- A job that builds project code and can publish.
- An image that is tagged before the scan.

## Verification And Proof

```bash
make verify
make test-integration
uv build --no-sources
```

After a release, pull the digest and start it.

Related: [deployment](deployment.md), [bump dependency](../recipes/bump-dependency.md).
