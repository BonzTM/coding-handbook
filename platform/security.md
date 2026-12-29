# Security Contract

Authentication, authorization and tenancy for every service.

## Default Approach

### Secure Start

- Authentication is on by default.
- A service refuses to start when authentication is off and the environment is not `development` or `test`.
- If the environment setting is absent, the service treats it as `production`.
- The local development principal exists only when authentication is off.

### User And Service Tokens

Services accept OAuth 2.0 bearer access tokens in JWT form from one OpenID Connect provider. Follow [RFC 9068](https://www.rfc-editor.org/rfc/rfc9068.html) and [RFC 8725](https://www.rfc-editor.org/rfc/rfc8725.html).

Validate all of these. Reject the token if one fails.

| Check | Rule |
|---|---|
| signature | key from the provider's JWKS, selected by `kid` |
| `alg` | fixed allowlist, by default `RS256` and `ES256`. Never `none`. Never take the choice from the token. |
| `typ` | `at+jwt`. If the provider cannot send it, record an ADR and separate access tokens from ID tokens by audience. |
| `iss` | exact match |
| `aud` | contains this service |
| `exp`, `nbf` | current time, with at most 60 seconds of clock skew |
| `sub`, `tenant_id` | present and not empty |

- Cache the JWKS. Refresh it on an unknown `kid`, at most once per minute.
- A provider outage must not stop validation with cached keys.
- Report "not ready" until the first JWKS fetch succeeds.
- Return 401 for every failure. Do not say which check failed.

### Claims And Roles

- `sub` identifies the caller. `tenant_id` identifies the tenant. `roles` is an array of strings.
- A role is `<resource>.<action>`, for example `orders.reader` and `orders.writer`.
- Authorization denies by default. Check it at the use-case boundary, not only in the route.
- Take the tenant from the token only. Never take it from a path, query, header or body.
- Every query on tenant data filters by tenant. A resource of another tenant returns 404.

### Service-To-Service

- Each service has its own identity. It gets a token with the client credentials grant and the audience of the called service.
- To act for a user, exchange the user's token with [RFC 8693](https://www.rfc-editor.org/rfc/rfc8693.html). Do not forward a token whose audience is another service.
- Do not use a shared static token.
- Network location is not authentication.

### Browsers

- A browser application uses a backend-for-frontend. The backend holds the tokens. The browser holds an `HttpOnly`, `Secure`, `SameSite=Lax` session cookie with the `__Host-` prefix.
- Do not store tokens in `localStorage` or `sessionStorage`.
- State-changing requests need CSRF protection.
- CORS is off by default. If it is necessary, use an exact origin allowlist.

### Secrets

- Secrets come from the platform secret store at run time.
- Never put them in source, images, logs, URLs, error bodies or command-line arguments.
- Every secret has an owner and a rotation procedure.

### Audit

- Record authentication failures, authorization denials and changes to data, permissions or configuration.
- Fields: `timestamp`, `actor`, `tenant`, `action`, `resource`, `result` (`success`, `failure`, `denied`), `request_id`.
- Write to a separate stream. The application log level must not affect it.

## Common Mistakes And Forbidden Patterns

- An authentication switch that is off by default.
- A warning in place of a refused start.
- Different claim names in two services.
- Authorization in the frontend only.
- An audit stream that `LOG_LEVEL=warn` silences.

## Verification And Proof

- Start with the production environment and authentication off. Confirm a nonzero exit.
- Send tokens with a wrong signature, issuer, audience, type and algorithm, an expired token, and a token without `tenant_id`. Confirm 401 for each.
- Use a valid token without the role. Confirm 403 and one audit event.
- Read a resource of another tenant. Confirm 404.
- Set the log level to `error`. Confirm that audit events still appear.
