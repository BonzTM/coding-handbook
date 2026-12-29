# Release Checklist

For an image or a binary. A library follows [release-library-version.md](../recipes/release-library-version.md).

## Before The Tag

- [ ] CI is green on the commit of `main` that you release.
- [ ] `CHANGELOG.md` has the version, the date and every change that an operator or a client can see.
- [ ] The previous version runs with the new schema. A new setting has a default, or the manifest sets it.
- [ ] You know the digest of the running version for a rollback.

## Release

- [ ] Push the tag. The [workflow](../templates/github-workflows-release.yml) runs the gate, builds, scans, pushes and attests.
- [ ] Copy the digest from the summary of the workflow into the manifests.

## Verification

- [ ] `gh attestation verify oci://<image>@<digest> --repo <org>/<repo>` succeeds.
- [ ] The image starts in a test environment. `/readyz` returns 200, and the start record has the version.
- [ ] A `SIGTERM` during a request loses nothing.

Continue with [rollout-and-slo-readiness.md](../../platform/process/rollout-readiness.md).
