# Release Checklist

Release checklist for .NET artifacts that should be traceable, reproducible enough, and safe to deploy.

## Source And CI

- [ ] `dotnet restore --locked-mode` succeeds on the release commit — every `packages.lock.json` is in sync with `Directory.Packages.props`, with no drift.
- [ ] Required CI stages passed on the release commit (the full `pwsh ./verify.ps1` matrix: restore (locked), format-check, build (warnings-as-errors), test, audit).
- [ ] `dotnet list package --vulnerable --include-transitive` is clean, or each finding has a documented, justified exception.
- [ ] Migrations, compatibility notes, and operator-facing config changes are documented.

## Artifact Quality

- [ ] The workflow run of the tag is green. It ran the gate, built once, scanned, pushed and attested.
- [ ] `gh attestation verify` accepts the digest from the job summary.
- [ ] The log records of the running container name the version of the tag.
- [ ] Native AOT or ReadyToRun, if used, has a current measurement and an ADR.

## Deploy Safety

- [ ] Readiness and shutdown behavior were smoke-tested on the release artifact: a SIGTERM during a slow request loses nothing.
- [ ] Schema or API changes have a backward-compatibility or rollback story; the migration step is explicit (`--migrate` flag or init job), never auto-run on normal startup per [../services/database.md](../services/database.md).
- [ ] Release notes mention new env vars, migration requirements, port changes, or dependency changes that matter to operators.
- [ ] Event or message contract changes have a compatibility, replay, and DLQ or rollback story that operators understand.

## Verification

```powershell
pwsh ./verify.ps1                                        # restore (locked), format-check, build (warnings-as-errors), test, audit
dotnet restore --locked-mode                             # lock files in sync on the release commit
dotnet list package --vulnerable --include-transitive    # audit posture is current
gh attestation verify oci://<image>@<digest> --repo <org>/<repo>
```
