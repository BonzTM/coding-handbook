# Checklist: Release

Use this for a deployment or a package. Rules: [CI and release](../operations/ci-and-release.md).

## Candidate

- [ ] `npm run verify`, the integration suite, and the contract, accessibility and security jobs are green on the release commit.
- [ ] The version and the lockfile are correct. A second maintainer approved the commit, when there is one.
- [ ] The changelog covers configuration, migrations, contracts, dependencies, security, resources and manual steps.
- [ ] A breaking change has a time window and a migration for consumers and operators.

## Artifact

- [ ] The backend runs the output of `tsc`. The frontend comes from `vite build`.
- [ ] The image or package contains no secret, local file or unwanted source map.
- [ ] A clean consumer installs the packed library and passes its type check.
- [ ] The digest leads to the revision, the lockfile, the SBOM, the provenance and the scan.
- [ ] Every environment gets the same artifact.

## Deployment

- [ ] The release job has the least permission and a short-lived identity.
- [ ] The migration runs first, and the previous version works with it.
- [ ] A smoke test in the first stage covers readiness, the critical behavior and telemetry.
- [ ] The observation time, the symptoms, the stop condition and the responsible person are named.
- [ ] The rollback names the previous artifact, the state of configuration, schema, messages and caches, and what cannot be undone.

## Proof

- [ ] The published version and digest are the ones of the candidate.
- [ ] The smoke test and the dashboard show the expected behavior.
- [ ] The promotion left an audit trail.
- [ ] The release notes are published, and the operators know about the release.
