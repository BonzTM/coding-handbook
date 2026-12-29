# Checklist: Security Review

Apply this to the surface that changed. Rules: [security](../operations/security.md) and the [security contract](../../platform/security.md).

## Threats And Input

- [ ] The assets, actors, boundaries, abuse cases and accepted risks are written down.
- [ ] HTTP, environment, database, message, file, browser storage and third-party input is parsed with Zod.
- [ ] Tests cover the limits of bytes, fields, depth, count, pages, concurrency, time and response.
- [ ] SQL has parameters. Paths, subprocess arguments, redirects and outbound addresses are restricted.
- [ ] There is no raw HTML, or one reviewed sanitizer with XSS tests.

## Identity And Browser

- [ ] The token tests of the [security contract](../../platform/security.md#user-and-service-tokens) pass, with a key rotation.
- [ ] The server authorizes every action on every resource, by tenant, and denies by default.
- [ ] Tests cover another user, a higher role, a removed role, a bulk endpoint and another tenant.
- [ ] The cookie, CSRF, CORS, CSP, frame, content-type, referrer and transport settings fit the deployed topology.
- [ ] No route guard or hidden control counts as authorization.

## Secrets, Data And Dependencies

- [ ] No secret is in source, Git history, images, build arguments, `VITE_*`, logs, traces, errors or fixtures.
- [ ] Classification, minimization, retention, deletion, access and telemetry of the data are proven.
- [ ] Audit records reach their own store, with safe fields and a rule for a failed write.
- [ ] Somebody reviewed the lockfile, transitive packages, install scripts, licenses, maintenance and advisories.
- [ ] `npm audit` passes, or each exception is recorded as [security.md](../operations/security.md#dependencies) says.

## Operations And Proof

- [ ] The process runs as non-root, with the least permission, a read-only root and injected secrets.
- [ ] Rate limits, timeouts, cancellation, retries, overload and idempotency do not multiply an attack.
- [ ] `SECURITY.md` names the supported versions and a private channel.
- [ ] The negative tests and the scans for secrets are linked.
- [ ] The review records its result, its conditions and the owner of each open risk.
