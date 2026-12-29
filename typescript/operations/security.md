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

WARNING: Do not use `createRemoteJWKSet` of `jose`. It has no refresh in the background. When `cacheMaxAge` ends, by default after ten minutes, each request waits for the provider, and an outage rejects every token. A longer `cacheMaxAge` keeps a withdrawn key for that time. While the provider is down, each unknown key ID also starts a new request.

Copy [provider-keys.ts](../reference/exampleservice/src/lib/auth/provider-keys.ts). It refreshes every hour in the background, tries an unknown key ID once each minute, and stops the cached keys after 24 hours without a refresh.

### Browser Applications

A React application calls only its own origin. A backend-for-frontend holds the tokens and adds them to calls. See [browsers](../../platform/security.md#browsers). This handbook has no backend-for-frontend reference. In development, the Vite proxy takes that role.

- Never put a token or a secret in a `VITE_*` variable. The browser receives it.
- Do not render raw HTML. If the product needs it, use one reviewed sanitizer with XSS tests.
- Where the HTML is served, set a CSP without `unsafe-inline` and `unsafe-eval`, and the frame, referrer, content-type and transport headers.

### Sessions And Identity

- Use the identity provider of the organization and a maintained library. Write no token scheme, password store, crypto or sanitizer of your own.
- Create a new session after a login and after a change of privileges. End the old one.
- Rate-limit the login. The answer and its timing do not show whether an account exists.

### Authorization

- Check the action and the loaded resource on the server. An opaque ID, a hidden button and CORS are not access control.
- Test another user, another tenant, a higher role, a role that was removed, and each bulk endpoint.
- Cache a decision only with the identity, resource, policy version, expiry and invalidation in its contract.

### Input And Output

- Parse HTTP, environment, database rows, events, files, browser storage and external responses with Zod before use. Bound bytes, depth, count, pages and time first.
- Use SQL parameters for values. Choose identifiers from a list in code. Encode output for its context.
- Keep a file path inside a fixed root. Check an upload by its content.
- Start a subprocess with an argument array and no shell.

### Secrets And Cryptography

- A secret never appears in source, an image, a build argument, a frontend bundle, a log, a trace, a snapshot or an error. See the [security contract](../../platform/security.md#secrets).
- Check at the start that a secret exists. Do not print it.
- Use the TLS of the platform and the algorithms that your organization approved.
- Encryption needs a threat, a key owner, rotation, recovery and an integrity check. Encoding and hashing are not encryption.

### Outbound Requests

- Take the origin from configuration. Never fetch a URL that a caller supplies.
- Refuse redirects, check the content type, bound the bytes, and set a time limit. Copy [fetch-json.ts](../reference/exampleservice/src/lib/http/fetch-json.ts).
- The [security contract](../../platform/security.md#outbound-requests) says when a caller's URL is allowed and which addresses to refuse. Add an egress rule in the network.

WARNING: A check inside the `lookup` option of a request is not enough. Node.js does not call it for a literal address such as `http://127.0.0.1`. `fetch` has no such option.

Check first, then connect to the address that you checked:

```ts
import { lookup } from "node:dns/promises";
import { request, type RequestOptions } from "node:https";
import { BlockList } from "node:net";

const refused = new BlockList();
const ipv4 = "0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.168.0.0/16 224.0.0.0/3";
const ipv6 = "::/128 ::1/128 64:ff9b::/96 fc00::/7 fe80::/10 ff00::/8";
for (const [family, list] of [["ipv4", ipv4], ["ipv6", ipv6]] as const) {
  for (const network of list.split(" ")) {
    const [address = "", prefix] = network.split("/");
    refused.addSubnet(address, Number(prefix), family);
  }
}

export async function requestPublicUrl(url: URL, options: RequestOptions) {
  if (url.protocol !== "https:" || url.port !== "") {
    throw new ServiceError("the URL is not allowed");
  }
  const found = await lookup(url.hostname.replace(/^\[|\]$/g, ""), { all: true });
  const [first] = found;
  const isRefused = found.some(({ address, family }) =>
    refused.check(address, family === 6 ? "ipv6" : "ipv4"),
  );
  if (first === undefined || isRefused) {
    throw new ServiceError("the address is not allowed");
  }
  return request(url, {
    ...options,
    lookup: (_host, { all }, done) => {
      if (all === true) done(null, [first]);
      else done(null, first.address, first.family);
    },
  });
}
```

`request` follows no redirect. Bound the time with a signal, and bound the bytes of the answer.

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
- Read the lockfile diff of every change.
- Run `npm audit` in the gate. Judge an advisory by reachability, severity and fix. An exception needs an owner, a reason, a compensating control, an issue and an expiry date. Never turn the audit off.

Publish packages with [trusted publishing](https://docs.npmjs.com/trusted-publishers). The workflow gets a short-lived identity. npm adds provenance [only when the repository and the package are public](https://docs.npmjs.com/trusted-publishers). For a private one, record the commit and the checksum in the release notes. Use `npm stage publish`, so that a maintainer approves the version with 2FA. Do not store an npm token.

### Audit

Use a separate logger with a fixed level. `LOG_LEVEL` must not change it. Emit the event where the outcome is known: in the error handler for a denial, and after the commit for a change. A write that lost its connection has the result `unknown`.

The `source` field is `request.ip`. By default, this is the direct peer. Give Fastify's `trustProxy` the networks of `HTTP_TRUSTED_PROXIES`, never `true`. The [configuration schema](../reference/exampleservice/src/config/index.ts) refuses `*` and a prefix of `/0`, because each caller could then choose its own address.

- Record facts and identifiers. A record contains no secret and no payload.
- Record a read of regulated data when a policy requires it. Law and policy set the retention, access, export and deletion of the audit records.
- Decide what happens when a critical record cannot be written. It must not disappear silently.

### Vulnerability Reports

A public service or package has a `SECURITY.md`: supported versions, a private channel, the time to an answer, and coordinated disclosure. Copy [the template](../templates/security-policy.md).

## Common Mistakes And Forbidden Patterns

- An authentication switch that defaults to off, or only logs a warning.
- A decoded token that nobody verified.
- An audit logger that shares the application log level.
- A frontend guard as the only authorization.
- An install script that runs because nobody looked.
- Client validation or a compile-time type as a security boundary.

## Verification And Proof

- Run the token, role, tenant and secure-start tests that the [security contract](../../platform/security.md#verification-and-proof) lists. Use a local provider with real keys.
- Add tests for injection, XSS, CSRF, SSRF, replay and oversized input where the boundary has them.
- For a sensitive change, name the assets, the boundaries, the abuse cases and the mitigations.
- In a test, rotate a key, withdraw a key, let the provider hang, and stop it for longer than a day.
- Scan the source, the images, the bundle, the source maps and the fixtures for secrets.
- Test the cookie, the CSP, CORS, TLS and the headers in the deployed topology.
- Exercise a rotation and the private report channel.
- Confirm that a clean `npm ci` reports no unreviewed install script.

Related: [data handling](../../platform/process/data-handling.md), [configuration](../foundations/configuration.md), and [HTTP services](../services/http-services.md).
