# Security

How to meet the [security contract](../../platform/security.md) in TypeScript.

## Default Approach

The platform contract owns authentication, claims, roles, tenancy, browser sessions and audit fields. This page owns the implementation. The baseline also follows the [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/).

### Secure Start

Reject an unsafe combination in the configuration schema, so that the process exits before it listens. An absent `APP_ENV` means production. See [config/index.ts](../reference/exampleservice/src/config/index.ts).

### Access Tokens

Use `jose`. [ADR 0003](../decisions/0003-jose-access-tokens.md) gives the reason.

- Pass `issuer`, `audience`, `algorithms`, `typ: "at+jwt"`, `requiredClaims`, `clockTolerance` and the clock to `jwtVerify`. A missing option is a missing check.
- Parse `sub`, `tenant_id` and `roles` with Zod after the signature check.
- Read the key address from the provider metadata, or from `AUTH_JWKS_URL`.

WARNING: Do not use `createRemoteJWKSet` with its default options. It drops the keys after ten minutes, so a longer provider outage rejects every token. While the provider is down, each unknown key ID also starts a new request.

Copy [provider-keys.ts](../reference/exampleservice/src/lib/auth/provider-keys.ts). It keeps the last keys and limits attempts to one each minute.

### Browser Applications

A React application calls only its own origin. A backend-for-frontend holds the tokens and adds them to calls. See [browsers](../../platform/security.md#browsers). This handbook has no backend-for-frontend reference. In development, the Vite proxy takes that role.

- Never put a token or a secret in a `VITE_*` variable. The browser receives it.
- Do not render raw HTML. If the product needs it, use one reviewed sanitizer with XSS tests.
- Set a CSP without `unsafe-inline` where the HTML is served.

### Input And Output

- Parse HTTP, environment, database rows, events, files and external responses with Zod before use. Bound the size first.
- Use SQL parameters for values. Choose identifiers from a list in code.
- Start a subprocess with an argument array and no shell.

### Outbound Requests

- Take the origin from configuration. Never fetch a URL that a caller supplies.
- Refuse redirects, bound the bytes, and set a time limit. Copy [fetch-json.ts](../reference/exampleservice/src/lib/http/fetch-json.ts).

### Dependencies

`.npmrc` holds the policy. Copy [the template](../templates/.npmrc).

| Setting | Effect |
|---|---|
| `min-release-age=3` | npm resolves only versions that are at least three days old, so others can report a malicious release first. `npm ci` still installs the locked versions. |
| `strict-allow-scripts=true` | the install fails when a dependency has an install script that `allowScripts` in `package.json` does not list |
| `allow-git=none`, `allow-remote=none` | every dependency comes from the registry |
| `engine-strict=true` | the install fails on the wrong Node release |

- Deny an install script with `npm install-scripts deny <package>`. Approve one only after you read it.
- For an urgent fix inside the three days, add the package to `min-release-age-exclude`. Remove the entry later.
- Dependabot waits for the same three days. The wait does not apply to security updates.
- Run `npm audit` in the gate. An exception needs an owner, a reason and an expiry date.

Publish packages with [trusted publishing](https://docs.npmjs.com/trusted-publishers). The workflow gets a short-lived identity, and npm adds provenance. Use `npm stage publish`, so that a maintainer approves the version with 2FA. Do not store an npm token.

### Audit

Use a separate logger with a fixed level. `LOG_LEVEL` must not change it. Emit the event where the outcome is known: in the error handler for a denial, and after the commit for a change. A write that lost its connection has the result `unknown`.

The `source` field is `request.ip`. Behind a proxy, set `trustProxy` to the address ranges of the proxy. Never set it to `true`, because then any client can choose its own address.

### Vulnerability Reports

A public service or package has a `SECURITY.md` with a private channel.

## Common Mistakes And Forbidden Patterns

- An authentication switch that defaults to off, or only logs a warning.
- A decoded token that nobody verified.
- An audit logger that shares the application log level.
- A frontend guard as the only authorization.
- An install script that runs because nobody looked.

## Verification And Proof

- Run the token, role, tenant and secure-start tests that the [security contract](../../platform/security.md#verification-and-proof) lists. Use a local provider with real keys.
- Rotate a key and stop the provider in a test.
- Search the frontend bundle for secret names.
- Confirm that a clean `npm ci` reports no unreviewed install script.

Related: [data handling](data-handling.md), [configuration](../foundations/configuration.md), and [HTTP services](../services/http-services.md).
