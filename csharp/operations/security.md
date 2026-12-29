# Security

Practical hardening guidance for .NET repos that need to reduce attack surface without becoming security theater.

## Default Approach

- Validate input at the boundary: HTTP, gRPC, CLI, files, and external callbacks.
- Authenticate with JWT bearer tokens validated against the issuer's JWKS; authorize with deny-by-default policies.
- Keep secrets out of source, logs, and exception output.
- Prefer platform primitives (ASP.NET Core auth, Data Protection, `System.Security.Cryptography`) over bespoke wrappers.
- Run NuGet supply-chain tooling as part of normal development and release flow.
- Browser-facing security headers (CSP, HSTS, frame options) and antiforgery live in [../services/web-apps.md](../services/web-apps.md); this doc governs everything behind them.

### Boundary Rules

- Endpoints validate shape, size, and authorization before calling core logic. Request DTOs carry DataAnnotations enforced by the built-in minimal-API validation (see [../services/http-services.md](../services/http-services.md)); Kestrel body-size limits stay on.
- File and path operations normalize and constrain allowed roots; never trust a user-supplied path:

```csharp
public static string ResolveUnder(string root, string userPath)
{
    string fullRoot = Path.GetFullPath(root);
    string full = Path.GetFullPath(Path.Combine(fullRoot, userPath));
    return full.StartsWith(fullRoot + Path.DirectorySeparatorChar, StringComparison.Ordinal)
        ? full
        : throw new UnauthorizedAccessException("path escapes allowed root");
}
```

  Ordinal comparison is correct for the Linux containers we ship; see [../foundations/cross-platform.md](../foundations/cross-platform.md) for Windows-dev caveats.
- Outbound clients constrain destinations and timeouts to reduce SSRF-style abuse: typed clients get a fixed `BaseAddress` from validated config (see [../recipes/add-external-client.md](../recipes/add-external-client.md)); never build an outbound URL from user input. Where user-supplied URLs are the feature, allow-list scheme and host and reject private/link-local address ranges after resolution.

### Authentication

The [security contract](../../platform/security.md#user-and-service-tokens) names every check. `OrdersSecurityExtensions` in the [references](../reference/exampleservice/README.md) implements them:

```csharp
options.Authority = auth.Authority;
options.MapInboundClaims = false;
options.IncludeErrorDetails = false; // the 401 must not say which check failed
options.RefreshInterval = TimeSpan.FromMinutes(1);
options.TokenValidationParameters.ValidAudience = auth.Audience;
options.TokenValidationParameters.ValidTypes = ["at+jwt", "application/at+jwt"];
options.TokenValidationParameters.ValidAlgorithms = ["RS256", "ES256"];
options.TokenValidationParameters.ClockSkew = TimeSpan.FromSeconds(60);
```

- The handler does not check the token type, the algorithm list, `sub` or `tenant_id` by itself. Set the first two, and check the claims in `OnTokenValidated`.
- `Auth:Enabled` is true in `appsettings.json`. Only `appsettings.Development.json` turns it off. An options validator stops the start in every other case ([secure start](../../platform/security.md#secure-start)).
- Report "not ready" until the first fetch of the signing keys succeeds. The handler keeps the keys after that, so an outage of the provider does not stop validation.
- A call to another service uses the client credentials grant. Do not forward the token of the user.

### Authorization

```csharp
builder.Services.AddAuthorizationBuilder()
    .SetFallbackPolicy(new AuthorizationPolicyBuilder().RequireAuthenticatedUser().Build())
    .AddPolicy(OrdersPolicies.Write, policy => policy.RequireRole(OrderRoles.Writer));
```

- The fallback policy protects every endpoint, also one that you map later. A probe opts out with `AllowAnonymous`.
- Name a policy after the capability. Attach it to the route.
- Check the role again in the use case. `CallerPrincipal` is its first parameter, so the rule also holds for a worker or a second transport.
- Take the tenant from `CallerPrincipal` only, and filter every query by it. Return "not found" for a resource of another tenant.
- For a rule that depends on the resource, load it first, and then check it in the use case.

### Secrets

Define both PROVENANCE (where the material comes from) and ROTATION (how new material reaches a running process) for every secret. "Keep secrets out of source and logs" is necessary but not sufficient.

- Provenance: in production, secrets are injected at runtime as environment variables or mounted files from an external secrets manager / KMS / vault (env-var configuration overrides and `AddKeyPerFile` are the two supported shapes). The app reads the injected material; it never embeds plaintext in source, image, or build args, and never appears in `appsettings.json`. `dotnet user-secrets` is for local development only. Route the specific manager (Vault, cloud KMS/Secrets Manager, sealed config) to [../decisions/framework-selection.md](../decisions/framework-selection.md).
- Validate required secret material at startup and fail fast if it is missing or empty, through the same options-pattern load path as the rest of configuration (`ValidateDataAnnotations` + `ValidateOnStart`; see [../foundations/configuration.md](../foundations/configuration.md)). Report which secret is missing by name; never log its value.
- Prefer short-lived, rotatable credentials over static long-lived ones. A credential that can be rotated cheaply is one you can revoke after a leak.
- Rotation: if rotation matters for a secret, the process must not pin it for its whole lifetime. Make new material reachable either by configuration reload (`reloadOnChange` on mounted files + `IOptionsMonitor<T>`) or by a rolling restart that re-runs the startup load. Decide the mechanism per secret and document it in the [runbook](../templates/runbook.md); rolling restart is the default unless live re-read is required. See [deployment.md](deployment.md) for how injection and rolling restarts are wired.
- Never log, serialize, or include secret values in exception messages, `ProblemDetails` responses, debug endpoints, or crash dumps. Redact before anything reaches a sink (see [data-handling.md](data-handling.md)).

### Data Protection

Anything the service must hold encrypted at rest under its own key — auth cookies, antiforgery tokens, password-reset and email-confirmation tokens, stored refresh tokens — goes through the ASP.NET Core Data Protection API, not hand-rolled AES.

- Set `SetApplicationName` explicitly and persist the key ring to shared storage when the service runs more than one replica; the in-container filesystem default silently breaks cookie and token round-trips across instances and restarts.
- Protect the persisted key ring itself (KMS/certificate protection per platform); route the concrete store to [../decisions/framework-selection.md](../decisions/framework-selection.md).
- Use purpose strings (`CreateProtector("Orders.RefreshTokens")`) so a payload protected for one purpose cannot be unprotected by another.
- Data Protection is for the service's own at-rest artifacts. Database-column encryption for user data is governed by [data-handling.md](data-handling.md).

### Audit Logging

The [audit contract](../../platform/security.md#audit) sets the events and the fields. In C#:

- Write the records with `AuditLogger` and its own logger category. A filter in code fixes the level of that category, so `Logging:LogLevel` cannot silence it.
- Record a failed authentication in `OnChallenge`, and a denial in an `IAuthorizationMiddlewareResultHandler`. Record a denial from Core in the exception handler.
- Record a change after the commit, not inside a transaction that can run again.
- Name a resource by its ID. Never write a payload, a token or a secret.
- Decide the retention and the access with the owner of the platform. Audit records stay longer than application logs.

### Supply-Chain Rules

- NuGetAudit runs on every restore (`NuGetAuditMode=all` from the `Directory.Build.props` template) and fails the build on high/critical advisories.
- `packages.lock.json` is committed and CI restores `--locked-mode`, so the dependency graph cannot drift silently; versions are centralized in `Directory.Packages.props`.
- Dependabot (from the [dependabot template](../templates/dependabot.yml)) keeps patches flowing; upgrades follow [../recipes/bump-dependency.md](../recipes/bump-dependency.md) and the [dependency-upgrade checklist](../checklists/dependency-upgrade.md).
- Review new dependencies for maintenance health, license, and security posture before adoption.

### Vulnerability Disclosure

Decide HOW a vulnerability reaches you before one does, so a reporter never has to choose between a public issue and silence.

- Every externally-facing service and every published library ships a `SECURITY.md` (root or `.github/`) from the [security-policy template](../templates/security-policy.md). Internal-only services may ship a trimmed version (or skip the file) but must still name an owner and a private triage path (in the [runbook](../templates/runbook.md) or service README).
- Give a PRIVATE report path — a GitHub private security advisory or a `security@<org>` alias — and say plainly: no public issue, PR, or discussion for an unpatched vulnerability. A missing report path is itself a risk; reporters fall back to public issues.
- Commit to an acknowledgement and triage SLA (e.g. ack within 2 business days, triage within 5) and keep the supported-versions table honest about what you actually patch.
- Hold a coordinated-disclosure posture: fix privately, agree an embargo/disclosure date with the reporter, then publish an advisory (with a CVE where applicable) and credit the reporter. Pair the fix with the dependency response in [../recipes/bump-dependency.md](../recipes/bump-dependency.md) when the vuln is in a dependency.

### Build Hardening

- Release builds under warnings-as-errors through the one gate: `pwsh ./verify.ps1`.
- The release workflow sets `ContinuousIntegrationBuild` for packages, so they hold no local path. It scans and attests images ([ci-and-release.md](ci-and-release.md)).
- Ship the chiseled, non-root runtime image from the [Dockerfile template](../templates/Dockerfile) — no shell, no SDK, no package manager in production layers; see [deployment.md](deployment.md).
- `ASPNETCORE_ENVIRONMENT=Production` keeps the developer exception page, detailed errors, and OpenAPI UI off outside Development — never re-enable them in production config.

## Common Mistakes And Forbidden Patterns

- secrets committed anywhere in the repo, including `appsettings.json`, examples, or tests
- a real secret baked into image layers or passed as a Docker `ARG`/build arg (it persists in layer history even if a later layer removes it)
- a secret value logged in startup, debug, or error output, or surfaced in an exception message or `ProblemDetails` body
- no rotation path, so a leaked credential is valid forever and cannot be cheaply revoked
- `.env` files used outside local development, or a real `.env` committed (commit `.env.example` only); `dotnet user-secrets` treated as a production mechanism
- `AllowAnonymous` on anything other than a probe or a public endpoint of the specification
- token validation with audience or issuer checks disabled "to make it work"
- `Auth:Enabled=false` in `appsettings.json`, or a warning in place of a refused start
- a role check on the route only
- path handling that assumes `Path.Combine` alone makes untrusted input safe
- homegrown crypto or token code when Data Protection or `System.Security.Cryptography` already solves it
- multi-replica services with an unconfigured Data Protection key ring, so sessions and protected tokens break on every deploy
- publicly disclosing an unpatched vulnerability (issue, PR, commit message, or release note) before a fix ships
- no private report path, so a reporter's only option is a public issue that exposes the flaw
- audit records without `"stream": "audit"`, so the platform cannot route them
- auditing reads at the same volume as writes, drowning the security signal in routine-access noise
- secret values or PII payloads written into audit records instead of redacted or referenced by resource id
- recording only successful actions, so authorization denials and authn failures leave no audit trail

## Verification And Proof

- run `pwsh ./verify.ps1` — restore (locked), format-check, build (warnings-as-errors), test, audit; the audit stage fails on high/critical advisories
- a startup test that Production with authentication off fails
- a test for each rejected token of the [security contract](../../platform/security.md#verification-and-proof), for a missing role, and for a resource of another tenant
- tests for path traversal and for outbound destinations
- release build audit showing no local paths or secret material embedded in the artifact
- image and log scan confirming no secret values appear in any layer, build arg, or emitted log line
- rotation exercised end to end: rotate the credential and confirm the running process picks up the new value (via config reload or rolling restart) without a redeploy of code
- startup fails fast and names the missing secret when required material is absent or empty
- dependency review for every newly introduced non-trivial package
- `SECURITY.md` present for externally-facing services and published libraries, naming a private report path (no public issue) and an acknowledgement/triage SLA
- disclosure path known and tested: a reporter (or internal tester) can reach the private channel and gets the documented acknowledgement
- one audit record for a failed authentication, a denial and a change, also with the log level `Error`
- audit records contain no secret or PII payloads — spot-check a denial and a privileged-write event to confirm sensitive data is redacted or referenced by id
