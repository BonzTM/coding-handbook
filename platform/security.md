# Security Contract

Authentication, authorization and tenancy for every service.

## Default Approach

### Secure Start

- Authentication is on by default.
- A service refuses to start when authentication is off and the environment is not `development` or `test`. Every other name, for example `staging`, has the rules of production.
- If the environment setting is absent, the service treats it as `production`.
- The local development principal exists only when authentication is off.

### User And Service Tokens

Services accept OAuth 2.0 bearer access tokens in JWT form from one OpenID Connect provider. Follow [RFC 9068](https://www.rfc-editor.org/rfc/rfc9068.html) and [RFC 8725](https://www.rfc-editor.org/rfc/rfc8725.html).

Validate all of these. Reject the token if one fails.

| Check | Rule |
|---|---|
| signature | key from the provider's JWKS, selected by `kid` |
| `alg` | fixed allowlist, by default `RS256` and `ES256`. Never `none`. Never take the choice from the token. |
| `typ` | `at+jwt` or `application/at+jwt`. If the provider cannot send it, record an ADR and separate access tokens from ID tokens by audience. |
| `iss` | exact match |
| `aud` | contains this service |
| `exp`, `nbf` | current time, with at most 60 seconds of clock skew |
| `sub`, `tenant_id` | present and not empty |

- Cache the JWKS. Refresh it every hour, so that a withdrawn key stops working. Also refresh on an unknown `kid`, at most once per minute.
- Refresh in the background. A request with a known key never waits for the provider, or a provider that hangs stalls every request.
- When the provider is down, use the cached keys for at most 24 hours. Many libraries expire them after minutes.
- Report "not ready" until the first JWKS fetch succeeds.
- Return 401 for every failure. Do not say which check failed.

### Claims And Roles

- `sub` identifies the caller. `tenant_id` identifies the tenant. `roles` is an array of strings.
- A role is `<resource>.<action>`, for example `orders.reader` and `orders.writer`.
- Authorization denies by default. Check it at the use-case boundary, not only in the route.
- For a request, take the tenant from the token only. Never take it from a path, query, header or body.
- For an event, take the tenant from the `tenantid` attribute.
- Every query on tenant data filters by tenant. A resource of another tenant returns 404.

### Service-To-Service

- Each service has its own identity. It gets a token with the client credentials grant and the audience of the called service.
- A service requests one token for each tenant that it acts for. The provider sets `tenant_id`. A role that crosses tenants needs an ADR.
- To act for a user, exchange the user's token with [RFC 8693](https://www.rfc-editor.org/rfc/rfc8693.html). Do not forward a token whose audience is another service.
- Do not use a shared static token.
- The connection to the broker uses TLS and verifies the server outside development. The service refuses to start with a plaintext address, or with credentials in the address, because an address appears in logs and errors.
- Network location is not authentication.

### Browsers

- A browser application calls only its own origin and uses a backend-for-frontend. The backend holds the tokens. The browser holds an `HttpOnly`, `Secure`, `SameSite=Lax` session cookie with the `__Host-` prefix.
- Do not store tokens in `localStorage` or `sessionStorage`.
- State-changing requests need CSRF protection.
- CORS is off by default. If it is necessary, use an exact origin allowlist.

### Outbound Requests

- Call only hosts from the configuration.
- If a feature must fetch a URL from a user, allow only `https` and the expected ports. Resolve the name, check every address, and connect to the address that you checked. A later lookup can give another address.
- Refuse loopback, private, link-local, multicast and unspecified addresses, in IPv4 and IPv6. The metadata service of a cloud is on a link-local address and gives out credentials.
- Check each redirect in the same way, or refuse redirects. Limit the time and the size of the response.

### Secrets

- Secrets come from the platform secret store at run time.
- Never put them in source, images, logs, URLs, error bodies or command-line arguments.
- Every secret has an owner and a rotation procedure. Rehearse the rotation once before release.
- Prefer short-lived credentials from the identity of the workload over stored keys.

### Audit

- The identity provider records successful logins. A service that creates its own session also records login, logout and session renewal.
- Record authentication failures, authorization denials and changes to data, permissions or configuration.
- An event consumer records a change that it decides itself, for example an automatic cancellation. A change that only follows from an event is covered by the record of the producer, and `event_id` in the log connects them.
- Add the fields `source` (client address, or service name for an event), `actor`, `tenant`, `action`, `resource`, `result` (`success`, `failure`, `denied`, or `unknown` for a write that was cut off before its result was known).
- Write the records to standard output in the [log format](operations.md#logs) with `"stream": "audit"`. The platform routes them by that field to a store with its own retention and access control. The operators of the application cannot change it.
- Use a logger that the application log level does not affect.
- `source` is the address of the direct peer. Read `X-Forwarded-For` only from the proxies in `HTTP_TRUSTED_PROXIES`, a list of networks. Refuse `*`, because each caller could then choose its own address.

## Common Mistakes And Forbidden Patterns

- An authentication switch that is off by default.
- A warning in place of a refused start.
- Different claim names in two services.
- Authorization in the frontend only.
- An audit stream that `LOG_LEVEL=warn` silences.

## Verification And Proof

- Start with the production environment and authentication off. Confirm a nonzero exit.
- Send tokens with a wrong signature, issuer, audience, type and algorithm, an expired token, and a token without `tenant_id`. Confirm 401 for each.
- Fetch a user URL that points to each refused address class, directly and through a redirect. Confirm that no connection opens.
- Use a valid token without the role. Confirm 403 and one audit event.
- Read a resource of another tenant. Confirm 404.
- Set the log level to `error`. Confirm that audit events still appear.
