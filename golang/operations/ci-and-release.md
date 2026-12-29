# CI And Release

How the gate runs, how an image or a module is released, and how dependencies stay current.

## Default Approach

### Gate

`make verify` is the only gate. People and CI run the same target. It runs, in order: module hygiene, format, generated code, lint, the import boundary probe, `go vet`, tests, race tests, `govulncheck` and a build. `make help` lists every target.

The [CI template](../templates/github-workflows-ci.yml) has four jobs:

| Job | Command | Needed when |
|---|---|---|
| verify | `make verify` | always |
| contract | `make api-breaking BASE=origin/main` | the project has a contract in `api/` |
| integration | `make integration` with `TEST_DATABASE_URL` | the project has a database |
| image | `docker build .` | the project ships an image |

- Put project targets in `project.mk`. The Makefile is identical in every project.
- Pin each action by commit SHA. Give each job the least permission, a timeout and a concurrency group.
- Do not make a stage optional because it is slow. Make it faster.

### Release An Image

1. Move the `Unreleased` section of `CHANGELOG.md` under the new version.
2. Tag a commit of `main`: `git tag -a v1.2.3 -m v1.2.3 && git push origin v1.2.3`. An annotated tag records who released the version and when.

The [release template](../templates/github-workflows-release.yml) then runs the gate, builds once, blocks on a fixable high finding, pushes the scanned image and attests its provenance and SBOM. It prints the digest. Deploy that digest to each environment. See [release evidence](../../platform/operations.md#release-evidence).

For a service of a [suite](../../platform/suite.md#ci-and-release), the workflow is in the root of the repository. It sets `SERVICE_DIR: services/orders` and the tag filter `orders/v*`. Every command and the build context are then in that directory. The tag `orders/v1.2.3` gives the image `ghcr.io/<org>/<repo>/orders:v1.2.3`.

Verify an image before a deployment:

```bash
gh attestation verify oci://ghcr.io/<org>/<repo>@sha256:<digest> --repo <org>/<repo>
```

For a service of a suite, the image is `ghcr.io/<org>/<repo>/<service>`.

### Release A Library Or A CLI

- A library release is a tag. See [release-library-version.md](../recipes/release-library-version.md).
- A CLI that Go users install is also a tag: `go install <module>/cmd/<app>@v1.2.3`.
- Add GoReleaser when you must ship binaries for several platforms. Attest them in the same way as an image.

### Dependencies

- [dependabot.yml](../templates/dependabot.yml) updates the application, the tools, the images and the actions each week. It waits seven days after a release. Security updates do not wait.
- Each update passes the full gate. Read the diff of `go.mod`. See [bump-dependency.md](../recipes/bump-dependency.md).
- Dependabot does not change the `go` line. Change it together with the Dockerfile.
- Outside GitHub, use Renovate with the same rules.

### Changelog

- Write an entry in the pull request that makes the change. Write it for the operator and the client: settings, migrations, contracts, defaults and behavior.
- For a changed event, say whether old and new consumers can run together, and whether old dead letters can be sent again.
- Use the sections of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). The tag has a `v`. The heading does not.

## Common Mistakes And Forbidden Patterns

- A release job that does not depend on the gate. A tag can point to a commit that never passed.
- A second build for production. Promote the digest.
- A merge of an update because the check is green, without a look at the diff.
- An action reference by tag.

## Verification And Proof

- The CI run of the release commit is green.
- The start record of the deployed instance shows the released version.
- `gh attestation verify` succeeds for the deployed digest.
