# Local Identity Provider

Keycloak with a committed realm, for local development and end-to-end tests. Its tokens pass every check in [security.md](../security.md#user-and-service-tokens).

> **Warning.** Never deploy this. The secrets are public, the server runs in development mode, and the traffic is not encrypted.

## Start

1. Copy this folder to `local-identity/` in the project.
2. Add `include: [local-identity/compose.yaml]` to `compose.yaml`.
3. Run `docker compose up --wait`.
4. Get a token and read it: `python3 local-identity/get_token.py writer`. The command fails when a claim is missing or wrong.

| Name | Kind | Roles |
|---|---|---|
| `writer` | user | `orders.reader`, `orders.writer` |
| `reader` | user, for the test of a missing role | `orders.reader` |
| `fulfillment` | service with the client credentials grant | `orders.reader` |

A backend-for-frontend uses the client `web` with the authorization code flow and PKCE. The client `command-line` exists only for `get_token.py`. It uses the password grant, which [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html#section-2.4) forbids, so no application may use it.

## Connect A Service

| Setting | Value |
|---|---|
| `APP_ENV` | `development`, because the issuer is not an `https` address |
| `AUTH_ISSUER` | `http://localhost:8090/realms/suite`, also inside a container, because the token contains this address |
| `AUTH_JWKS_URL` | inside a container only: `http://identity:8090/realms/suite/protocol/openid-connect/certs`. There, `localhost` is the service itself |
| `AUTH_AUDIENCE` | `orders` |

## Change It For The Project

Edit `suite-realm.json`, then run `docker compose down` and start again. Keycloak imports the file only into an empty server.

- Replace `orders` in the roles, the scope mapping and the audience mapper with the name of the service. Change `AUDIENCE` in `get_token.py`.
- For a second service, add a client scope with its audience and roles. Give it only to the clients that call this service.
- Give each new client the attribute `access.token.header.type.rfc9068: "true"`. Without it, Keycloak writes the header type `JWT`, and every service returns 401. In the console, it is the client setting `Use "at+jwt" as access token header type`. A production realm needs it too.
- Every token has the fixed claim `tenant_id: default`. With several tenants, the value must come from the user or the client.
- The users have fixed IDs, so that local data keeps its owner after a restart.

## Proof

- `get_token.py` exits 0 for `writer`, `reader` and `fulfillment`.
- A write with the token of `reader` returns 403. A changed token returns 401.
