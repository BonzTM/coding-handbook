# Identity And Access

How a Go service authenticates a caller and authorizes an action. The token rules, claim names and role names are in the [security contract](../../platform/security.md). This page says how Go implements them.

## Default Approach

### Validate Tokens

Copy [internal/auth](../reference/exampleservice/internal/auth/). It uses `golang-jwt/jwt/v5` for the token and `keyfunc/v3` for the keys.

- Create the parser with a fixed algorithm list, the issuer, the audience, a required expiry and a clock. An option that you forget is a check that does not run.
- Check `typ`, `sub` and `tenant_id` yourself. The library does not.
- Without `AUTH_JWKS_URL`, the verifier reads the key address from the discovery document of the issuer. It refuses a document that names another issuer.
- Log the reason of a refusal. The client only sees 401.

| Situation | Behavior |
|---|---|
| no key set yet | the instance is not ready, and a request gets 503. The token can be valid, so 401 would be false. |
| every hour | the keys are fetched again in the background, so a withdrawn key stops working. A request with a known key never waits. |
| provider down later | validation continues with the keys in memory for 24 hours, then as without keys |
| unknown `kid` | one refresh per minute at most |
| response of the provider over 1 MiB | the fetch fails |

### Carry The Caller

The transport puts a `core.Principal` in the context. `core.PrincipalFrom` reports its absence, so code fails closed. Core code never sees a token.

### Authorize

- Each use case starts with `core.Authorize(ctx, role)`. A new transport or a new route cannot forget it.
- `Authorize` returns the principal. The use case takes the tenant from it and passes the tenant to every query.
- Check ownership in the use case, after the read. Return "not found" when the caller must not know that the resource exists.
- Every query on tenant data has `tenant_id` in its `WHERE` clause and in its unique keys. Row-level security in PostgreSQL is a second barrier. Add it when a tenant leak is the main risk, and record an ADR.

### Call Another Service

- Get a token with the client credentials grant. `golang.org/x/oauth2/clientcredentials` caches and renews it.
- Request the audience of the called service, and one token for each tenant.
- Read the client secret from the configuration. Never log the token.

### If The Project Must Own Credentials

Use an identity provider first. If the specification rules it out, write an ADR and follow these rules:

- **Passwords:** Argon2id from `golang.org/x/crypto/argon2` with the [OWASP parameters](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) and a salt for each user. Limit the attempts for each account.
- **API keys:** create 32 random bytes. Show the key once. Store its SHA-256 hash, an identifier, the owner, the roles and an expiry. Compare with `subtle.ConstantTimeCompare`.

## Common Mistakes And Forbidden Patterns

- A role check in the route only.
- A tenant from the path, a header or the body.
- `jwt.Parse` without `WithValidMethods`.
- A service that starts without authentication because a setting is absent.
- An ID token in place of an access token.

## Verification And Proof

- [auth_test.go](../reference/exampleservice/internal/auth/auth_test.go) refuses each wrong token: signature, algorithm, type, issuer, audience, expiry and each missing claim.
- One test proves that a caller without the role gets 403 and an audit record.
- One test proves that a caller of another tenant gets 404.
- One test proves that validation survives an outage of the provider.
