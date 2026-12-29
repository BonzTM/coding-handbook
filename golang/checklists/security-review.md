# Security Review Checklist

For a change to a boundary, authentication, permissions, secrets, files, commands, outbound calls, cryptography or the build. Rules: [security.md](../operations/security.md) and [identity-and-access.md](../operations/identity-and-access.md).

## Identity

- [ ] Each new route, method and mode requires a caller, or a reason is written down.
- [ ] Each use case checks a role. The ownership check follows the read.
- [ ] The tenant comes from the token or from the event envelope only.
- [ ] A test covers a missing role and another tenant.

## Input

- [ ] The size is limited before the first read. So are counts, depth and time.
- [ ] A user-supplied path goes through `os.Root`.
- [ ] A user-supplied address goes through an allowlist.
- [ ] SQL and commands have parameters, not joined text.

## Secrets And Data

- [ ] No secret in the source, the image, an argument, a log or an error.
- [ ] Each secret has an owner and a rotation procedure.
- [ ] Each new field has a class. Restricted data is not in logs, metrics or traces.
- [ ] A change to data, a refusal and a failed authentication have an audit record.

## Build

- [ ] A new dependency passed the questions of [framework-selection.md](../decisions/framework-selection.md).
- [ ] A new action is pinned by SHA, and its job has the least permission.

## Verification

- [ ] A negative test exists for each box that applies.
- [ ] `make vuln` passes.
- [ ] `APP_ENV=production` with authentication off does not start.
