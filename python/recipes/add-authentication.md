# Recipe: Add Authentication

Use this to connect a service to its identity provider, add a role, or protect a new use case. [Platform security](../../platform/security.md) owns the rules: which checks a token must pass, the claims, the role names and the tenant rules.

`PyJWT` with its `crypto` extra is the token library. It verifies signatures and registered claims. [The reference](../reference/exampleservice/src/exampleservice/clients/identity.py) adds what it does not do: the `typ` check, the tenant claim, and an asynchronous key cache.

## Safety Rules

- Never decode a token with `verify_signature: False` to decide anything.
- Never take the algorithm list from the token or from the key set.
- Never log a token, or say in the response which check failed.
- Do not use `jwt.PyJWKClient`. It blocks the event loop, and its default cache drops the keys after five minutes, so a provider outage stops the service.

## Files To Touch

- deployment settings: `AUTH_ISSUER`, `AUTH_AUDIENCE`, and `AUTH_JWKS_URL` only for a provider without a discovery document
- `src/<app>/core/service.py` for the role check
- `src/<app>/api/http/orders.py` or the new router, which passes the caller
- tests with a permitted caller, a caller without the role and a caller of another tenant

## Steps

### Connect the provider

1. Register the service at the provider. Its audience is the service name.
2. Configure the provider to issue access tokens with the claims in [the token example](../../platform/fixtures/access-token-claims.json).
3. Set `AUTH_ISSUER` to the exact `issuer` value of the discovery document. A trailing slash matters.
4. Allow egress from the service to the provider.
5. Start the service. `/readyz` returns 503 until the first key fetch succeeds.

### Protect a use case

1. Name the role `<resource>.<action>`.
2. Give the use case a `principal` parameter.
3. Call `_authorize()` as the first statement, before any read or write. It records a denial in the audit stream.
4. Pass `principal.tenant_id` to every repository call. A missing row and a row of another tenant give the same `NotFound` error.
5. Record a success audit event after a change commits.

### Work with a local provider

[The local identity provider](../../platform/local-identity/README.md) is a Keycloak with a tested realm. Use it to try roles and denials.

1. Copy its folder and include its Compose file, as its page says. It needs 1 GB of memory.
2. Set `AUTH_ISSUER=http://localhost:8090/realms/suite` and `AUTH_AUDIENCE=orders`, and remove `AUTH_ENABLED=false`.
3. In a container, also set `AUTH_JWKS_URL`, because `localhost` is the service itself there.
4. Get a token with `python3 local-identity/get_token.py writer`, and send it as a bearer token.

The reference service answers 200 to `reader`, 403 to a write of `reader`, and 401 to a changed token.

### Work without a provider

Set `APP_ENV=development` and `AUTH_ENABLED=false`. Every request then runs as one fixed developer. Settings refuse this in any other environment.

## Invariants To Preserve

- `AuthenticationMiddleware` covers every path that is not a probe. A new route needs no opt-in.
- `core` receives a `Principal`. It never sees a token or a header.
- [The key cache](../../platform/security.md#user-and-service-tokens) is refreshed by the `signing-key-refresh` worker. A request with a known key never waits for the provider. Only an unknown key can wait, at most once per minute.
- After 24 hours without a successful refresh, requests get 503 and `/readyz` fails.

## Proof

```bash
uv run pytest tests/unit/clients/test_identity.py tests/unit/api/http/test_access.py
uv run pytest tests/unit/test_config.py
make verify
```

`test_identity.py` has one deny case for each platform rule. Add a case when you add a rule. For a new use case, prove the 403 with one audit event and the 404 for another tenant.
