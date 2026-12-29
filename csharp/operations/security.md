# Security

How to protect a C# service. Tokens, roles, tenancy, browsers and audit fields belong to the [security contract](../../platform/security.md). Headers, cookies and antiforgery of server-rendered pages are in [web-apps.md](../services/web-apps.md).

## Default Approach

- Check every input at the boundary: HTTP, gRPC, CLI, files, events and callbacks.
- Use the platform primitives: the JwtBearer handler, Data Protection and `System.Security.Cryptography`. Write no own cryptography.

### Boundary Rules

- Validate the form, the size and the permission before Core runs ([http-services.md](../services/http-services.md#request-validation)).
- Never trust a path from a user. `Path.Combine` alone does not keep it inside a folder:

  ```csharp
  public static string ResolveUnder(string root, string userPath)
  {
      string fullRoot = Path.TrimEndingDirectorySeparator(Path.GetFullPath(root));
      string full = Path.GetFullPath(Path.Combine(fullRoot, userPath));
      return full.StartsWith(fullRoot + Path.DirectorySeparatorChar, StringComparison.Ordinal)
          ? full
          : throw new UnauthorizedAccessException("path escapes allowed root");
  }
  ```

  The ordinal comparison is right for Linux. For Windows, see [cross-platform.md](../foundations/cross-platform.md).
- Give each outbound client a fixed `BaseAddress` from configuration ([add-external-client.md](../recipes/add-external-client.md)). Never build the host from input.

### URLs From A User

Only when the specification asks for it, for example for a webhook. The [outbound rules](../../platform/security.md#outbound-requests) apply. Allow `https` and the expected ports, set a timeout and `MaxResponseContentBufferSize`, and use this handler. It checks the address at the moment of the connection, so a second lookup of the name cannot give another one:

```csharp
internal static class PublicHttpHandler
{
    private static readonly IPNetwork[] _refused =
    [
        .. new[]
        {
            "0.0.0.0/8", "10.0.0.0/8", "100.64.0.0/10", "127.0.0.0/8", "169.254.0.0/16", "172.16.0.0/12",
            "192.0.0.0/24", "192.168.0.0/16", "198.18.0.0/15", "224.0.0.0/3",
            "::/96", "64:ff9b::/96", "64:ff9b:1::/48", "2002::/16", "fc00::/7", "fe80::/10", "fec0::/10", "ff00::/8",
        }.Select(IPNetwork.Parse),
    ];

    public static SocketsHttpHandler Create() => new()
    {
        AllowAutoRedirect = false, // each redirect would need the same checks
        UseProxy = false,          // a proxy would connect to an address that nobody checked
        ConnectCallback = static (context, token) => ConnectAsync(context.DnsEndPoint, token),
    };

    internal static bool IsPublic(IPAddress address)
    {
        var actual = address.IsIPv4MappedToIPv6 ? address.MapToIPv4() : address;
        return !Array.Exists(_refused, network => network.Contains(actual));
    }

    private static async ValueTask<Stream> ConnectAsync(DnsEndPoint target, CancellationToken cancellationToken)
    {
        var addresses = await Dns.GetHostAddressesAsync(target.Host, cancellationToken);
        if (addresses.Length == 0 || !Array.TrueForAll(addresses, IsPublic))
        {
            throw new HttpRequestException("The address is not public.");
        }

#pragma warning disable CA2000 // The stream owns the socket.
        var socket = new Socket(SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
#pragma warning restore CA2000
        try
        {
            await socket.ConnectAsync(addresses, target.Port, cancellationToken); // the addresses that were checked
            return new NetworkStream(socket, ownsSocket: true);
        }
        catch
        {
            socket.Dispose();
            throw;
        }
    }
}
```

Test every class of address, `::ffff:127.0.0.1` too, and confirm that no connection opens. Copy [PublicHttpHandlerTests](../reference/exampleservice/tests/Orders.UnitTests/Recipes/PublicHttpHandlerTests.cs).

### Authentication

`OrdersSecurityExtensions` in the [references](../reference/exampleservice/README.md) implements every check of the [contract](../../platform/security.md#user-and-service-tokens):

```csharp
options.Authority = auth.Authority;
options.MapInboundClaims = false;
options.IncludeErrorDetails = false; // the 401 must not say which check failed
options.TokenValidationParameters.ValidAudience = auth.Audience;
options.TokenValidationParameters.ValidTypes = ["at+jwt", "application/at+jwt"];
options.TokenValidationParameters.ValidAlgorithms = ["RS256", "ES256"];
options.TokenValidationParameters.ClockSkew = TimeSpan.FromSeconds(60);
```

- Never embed a key. `SigningKeyCache` fetches the keys and implements the [cache rules](../../platform/security.md#user-and-service-tokens). One background loop refreshes every hour, and a minute after an unknown key ID. A request only reads the cache, so a provider that hangs delays nobody.
- The `ConfigurationManager` of the handler does not meet these rules. It keeps old keys forever and refreshes only when a request arrives, by default after 12 hours.
- Without a successful refresh for 24 hours, the keys stop. The service then answers 503 and is not ready. It does not answer 401, because a client would throw away its good token.
- The handler does not check the token type, the algorithm list, `sub` or `tenant_id` by itself. Set the first two, and check the claims in `OnTokenValidated`.
- Keep `RequireHttpsMetadata` on outside local development.
- `Auth:Enabled` is true in `appsettings.json`. Only `appsettings.Development.json` turns it off. An options validator stops the start in every other case ([secure start](../../platform/security.md#secure-start)).
- Report "not ready" until the first fetch of the signing keys succeeds. A shorter outage of the provider does not matter after that.
- A call to another service uses the client credentials grant. Do not forward the token of the user, and do not use a shared static key.

### Authorization

```csharp
builder.Services.AddAuthorizationBuilder()
    .SetFallbackPolicy(new AuthorizationPolicyBuilder().RequireAuthenticatedUser().Build())
    .AddPolicy(OrdersPolicies.Write, policy => policy.RequireRole(OrderRoles.Writer));
```

- The fallback policy protects every endpoint, also one that you map later. A probe opts out with `AllowAnonymous`.
- Name a policy after the capability. Attach it to the route.
- Read claims only in `CallerClaims`. No other code knows the name of a claim.
- Check the role again in the use case. `CallerPrincipal` is its first parameter, so the rule also holds for a worker or a second transport.
- Take the tenant from `CallerPrincipal` only, and filter every query by it. Return "not found" for a resource of another tenant.
- For a rule that depends on the resource, for example ownership, load it first. Then check it in the use case. Do not spread such checks over endpoints or helpers.

### Database Connection

Outside Development and Test, the connection string needs `SSL Mode=VerifyFull` ([reason](../../platform/operations.md#data)). `DatabaseOptionsValidator` stops the start without it, because the default mode of Npgsql is `Prefer`. For a private authority, add `Root Certificate=<path>`. The broker needs [the same](../services/eventing-and-messaging.md#broker-connection).

### Secrets

- Production gets secrets as environment variables or mounted files (`AddKeyPerFile`) from a secret manager. Choose it in [framework-selection.md](../decisions/framework-selection.md). `dotnet user-secrets` is for a workstation only.
- Never put a secret into source, `appsettings.json`, an image, a build argument, a log, an exception, a problem body or a dump. A build argument stays in the layer history, also when a later layer removes it.
- Validate that each required secret exists at startup. Name the missing key, never its value.
- Prefer the identity of the workload with credentials that live for a short time over a stored key.
- Decide for each secret how a new value reaches the process, and write it into the [runbook](../templates/runbook.md). The default is a rolling restart. For a change without a restart, mount a file, and read it with `reloadOnChange` and `IOptionsMonitor<T>`.
- Commit `.env.example` only, never a real `.env`.

### Data Protection

Use the Data Protection API for what the service must read back later: authentication cookies, antiforgery tokens, reset links, refresh tokens. Encryption of user data in columns is in [data-handling.md](../../platform/process/data-handling.md).

- Set `SetApplicationName`, and keep the key ring in shared storage. The default is a file in the container, so a second replica or a restart cannot read the cookies.
- Protect the key ring with a key service or a certificate.
- Use one purpose string for each use, for example `CreateProtector("Orders.RefreshTokens")`. A value for one use is then invalid for another.

### Audit Logging

The [audit contract](../../platform/security.md#audit) sets the events, the fields and the storage. In C#:

- Write the records with `AuditLogger` and its own logger category. A filter in code fixes the level of that category, so `Logging:LogLevel` cannot silence it.
- Record a failed authentication in `OnChallenge`, and a denial in an `IAuthorizationMiddlewareResultHandler`. Record a denial from Core in the exception handler.
- Record a change after the commit, not inside a transaction that can run again. `TrackAsync` records `unknown` when the deadline or a lost connection cuts the write off.
- Do not record ordinary reads. They hide the important records. Record a read only when a law or a contract requires it.
- `source` is the address of the peer, or of the client behind a [trusted proxy](../services/http-services.md#middleware-order). A worker records the `source` of the event.
- Name a resource by its ID. Never write a payload, a token or a secret.

### Supply Chain

- NuGetAudit runs in every restore and fails on a high or critical advisory. The audit stage of the gate reports every severity.
- Lock files are committed, and the gate restores in locked mode. Versions live in `Directory.Packages.props`.
- Follow [bump-dependency.md](../recipes/bump-dependency.md). Review a new package for maintenance, license and security first.

### Vulnerability Disclosure

Decide how a report reaches you before the first one arrives. Without a private path, a reporter can only use a public issue.

- A public service and a published library ship [SECURITY.md](../templates/security-policy.md) with a private channel: a GitHub security advisory or an address. An internal service names an owner and a path in its runbook.
- State the time for the first answer and for the assessment, and which versions get fixes.
- Repair in private, agree on a date with the reporter, then publish an advisory. Do not mention the problem in a commit message or an issue before that.

### Build Hardening

- The image has no shell, no SDK and no package manager, and it does not run as root ([deployment.md](deployment.md)).
- `ASPNETCORE_ENVIRONMENT=Production` keeps the developer exception page and the OpenAPI endpoint off. Never turn them on in production.
- The release workflow sets `ContinuousIntegrationBuild` for packages, so they hold no local path. It scans and attests images ([ci-and-release.md](ci-and-release.md)).

## Common Mistakes And Forbidden Patterns

- `AllowAnonymous` on anything other than a probe or a public endpoint of the specification.
- A role check on the route only.
- Issuer or audience validation turned off "to make it work".
- `Auth:Enabled=false` in `appsettings.json`, or a warning in place of a refused start.
- A secret that cannot be replaced without a new build.
- A replica with its own Data Protection keys.
- Audit records for successes only.

## Verification And Proof

- Production with authentication off does not start. Production without `SSL Mode=VerifyFull` does not start.
- A test for each rejected token of the [security contract](../../platform/security.md#verification-and-proof), for a missing role, and for a resource of another tenant.
- Tests for path traversal and for outbound destinations.
- One audit record for a failed authentication, a denial and a change, also with the log level `Error`. No record holds a payload.
- Start fails and names the key when a required secret is missing.
- Withdraw a signing key. Its tokens fail within the hour, without any request. With a provider that hangs, known keys work until 24 hours have passed.
- Replace a credential in a test environment. The process uses the new one without a new build.
- Scan an image and a log for secrets.
- Send a test report through the private channel.
- Run `pwsh ./verify.ps1`.
