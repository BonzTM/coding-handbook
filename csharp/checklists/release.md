# Release Checklist

For a service. A library follows [release-library-version.md](../recipes/release-library-version.md).

## Before The Tag

- [ ] CI is green on the commit of `main`, on three systems and with the integration job.
- [ ] The audit is clean, or each exception has a reason.
- [ ] The changelog has the version and the date. It names new keys, migrations, ports and contract changes.
- [ ] The previous version runs on the new schema. You know which migration a rollback allows.
- [ ] An event change says what happens to old events and to a mixed rollout.

## The Tag

- [ ] Tag the commit as `v1.2.3`, and push the tag.
- [ ] The workflow is green. It ran the gate, built once, scanned, pushed and attested.

## After It

- [ ] `gh attestation verify oci://<image>@<digest> --repo <org>/<repo>` accepts the digest of the job summary.
- [ ] The logs of the started image name the version of the tag.
- [ ] A SIGTERM during a slow request loses nothing.
- [ ] Native AOT or ReadyToRun, if used, has a current measurement and an ADR.
- [ ] Continue with [rollout-readiness.md](../../platform/process/rollout-readiness.md).
