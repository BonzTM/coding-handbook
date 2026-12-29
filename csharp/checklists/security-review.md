# Security Review Checklist

For a change of a boundary, authentication, permissions, secrets, an outbound client or the build. [security.md](../operations/security.md) has the rules.

## Input

- [ ] Form, size and permission are checked before Core works with the data. Every read of input has a limit.
- [ ] A path from input stays inside its root. A test proves it.
- [ ] No outbound address comes from input, or an allowlist limits it. Every outbound call has a timeout.
- [ ] SQL, commands and HTML never contain joined input.
- [ ] An error names no internal type and repeats no text of an exception.

## Identity And Permission

- [ ] The fallback policy covers the endpoint. `AllowAnonymous` is only on probes and on public endpoints of the specification.
- [ ] The use case checks the role and takes the tenant from `CallerPrincipal`. Tests prove 403, and 404 for another tenant.
- [ ] Each rejected token of the [security contract](../../platform/security.md#verification-and-proof) has a test.
- [ ] Production does not start without authentication, without `SSL Mode=VerifyFull`, or with a proxy list that trusts everyone.
- [ ] A failed authentication, a denial and a change each write one audit record, also at the log level `Error`.

## Secrets And Data

- [ ] No secret in source, tests, logs, errors, build arguments or image layers.
- [ ] A missing secret stops the start. The message names the key, not the value.
- [ ] The runbook says who owns each secret and how a new value reaches the process. Somebody tried it once.
- [ ] A database or parser error with a marked value leaves no trace of it in logs and spans.
- [ ] Only `System.Security.Cryptography`, Data Protection and the JwtBearer handler. Secrets are compared with `CryptographicOperations.FixedTimeEquals`.
- [ ] An `unsafe` block has a measured reason.

## Supply Chain And Build

- [ ] The audit is clean, or each exception has a reason, an owner and a date.
- [ ] You checked the maintenance, the license and the history of a new package. It comes from the source in `nuget.config`.
- [ ] Every action of a workflow has a full commit SHA, and each job has the least permission.
- [ ] The image is chiseled and does not run as root. No package or image contains a local path.
- [ ] A private way to report a vulnerability exists.

## Verification

```powershell
dotnet list package --vulnerable --include-transitive
pwsh ./verify.ps1 -Integration
```

- [ ] A scan of the image and of the logs finds no secret.
