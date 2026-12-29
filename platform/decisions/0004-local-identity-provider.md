# 0004. Keycloak as the local identity provider

- Status: accepted
- Date: 2026-12-29

## Context

[security.md](../security.md#user-and-service-tokens) rejects a token without the header type `at+jwt`, the audience of the service, `sub` or `tenant_id`. [suite.md](../suite.md#local-development) requires a local provider with test users. No page named one. Each project had to choose a product and find the claim settings, and a wrong setting gives 401 for every request.

## Decision

Use Keycloak from [local-identity/](../local-identity/README.md). The realm is a committed file, and the image is pinned by tag and digest.

Tested on 2026-12-29 with a memory limit of 1 GB:

- The authorization code flow with PKCE, the client credentials grant and the password grant each gave a token with every required claim.
- The Go reference service accepted the tokens. It answered 200 and 201 for `writer`, 403 for a write of `reader`, and 401 for a changed token.

## Alternatives

- **A mock token server.** Rejected. The one that was tried, `mock-oauth2-server` 8.1.1, gave a token to an unknown user, so a test with it does not prove a login.
- **The authentication switch of the service.** Rejected. It skips the code that production depends on.
- **Another full provider.** Not tested, because Keycloak met every requirement.

## Consequences

- The local stack needs about 640 MB more memory and a few seconds to start.
- Keycloak writes the header type `JWT` by default. Each new client needs one attribute, also in production.
- The choice covers local work only. The owner of a project names the production provider.
- Reopen this when an update removes the `at+jwt` setting or the import of a realm file.
