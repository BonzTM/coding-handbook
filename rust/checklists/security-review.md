# Security Review Checklist

Review checklist for a change to a boundary, authentication, secrets, an outbound client, a dependency, or `unsafe` code. The rules are in [../operations/security.md](../operations/security.md).

## Input

- [ ] Size, count, and depth are limited before parsing.
- [ ] Input becomes a checked type before any logic uses it.
- [ ] File paths stay inside a fixed root after `canonicalize`.
- [ ] Outbound hosts come from the configuration. A URL from a user goes through the client that refuses private addresses. Redirects are off.
- [ ] No shell receives a string built from input.
- [ ] SQL uses the checked macros or `push_bind`. Each `AssertSqlSafe` was read.
- [ ] Arithmetic on outside values uses checked or saturating operations.

## Identity

- [ ] The use case takes the caller and checks the role first.
- [ ] Tests cover a missing role and another tenant.
- [ ] The verification key fixes the token algorithm. Type, issuer, audience, expiry, and subject are required.
- [ ] Secrets are compared in constant time.
- [ ] Failure responses do not say which check failed.

## Secrets And Data

- [ ] Each secret is a `SecretString` and is exposed in one place.
- [ ] It has no flag. `--help`, `Debug` output, errors, and logs do not show it. A test proves it.
- [ ] No log or span holds the text of a database, parser, or token error.
- [ ] Rotation works and is in the runbook.
- [ ] Personal data is classified. See [data-handling.md](../../platform/process/data-handling.md).

## Dependencies

- [ ] `make deny` passes. New exceptions have a reason, an owner, and an end.
- [ ] New crates were checked for build scripts, procedural macros, C code, and maintenance.
- [ ] The `Cargo.lock` diff was read.

## Unsafe Code

- [ ] The change adds none, or a decision record approves it.
- [ ] It is in its own crate. Each block has a `SAFETY` comment that a second person checked.
- [ ] Miri passes.

## Audit And Exposure

- [ ] Denied requests and writes produce an audit record without a body.
- [ ] Unsafe modes need an explicit setting and are refused outside `development` and `test`.
- [ ] The probe port and gRPC reflection are not reachable from outside.

## Verification

```bash
make verify
```
