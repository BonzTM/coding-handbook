# Security

How to keep a Go service hard to attack. Tokens and permissions are in [identity-and-access.md](identity-and-access.md). Shared rules are in the [security contract](../../platform/security.md).

## Default Approach

### Untrusted Input

- Parse at the boundary into a typed value. Limit its size before you read it.
- **Files:** open a user-supplied path with [`os.Root`](https://pkg.go.dev/os#Root). It refuses every path that leaves the directory, also through a symbolic link. `filepath.Clean` alone does not.
- **Archives:** limit the number of entries and the total unpacked size. Write through `os.Root`.
- **SQL:** use parameters. A column name from the user must come from an allowlist.
- **Commands:** pass arguments to `exec.CommandContext` as a list. Never start a shell. Put `--` before a user value.
- **Outbound URLs:** use an allowlist of hosts. If any host is allowed, check the resolved address in `net.Dialer.Control` and refuse private ranges. A check before the call does not survive a DNS change.
- **HTML:** use `html/template`. See [web-apps.md](../services/web-apps.md).

### Secrets

- `internal/config` reads each secret once from the environment or from a mounted file.
- Give a secret that travels through several packages its own type. `slog` calls `LogValue` only for a value that is itself the attribute. In a struct or a slice, the JSON handler uses `MarshalText`, and `fmt` uses `String`. Define all three:

  ```go
  type Secret string

  func (Secret) LogValue() slog.Value         { return slog.StringValue("[redacted]") }
  func (Secret) MarshalText() ([]byte, error) { return []byte("[redacted]"), nil }
  func (Secret) String() string               { return "[redacted]" }
  ```

  A conversion to `string` still shows the value. The code that needs it converts at the last moment.
- An error names the key, never the value.
- The [security contract](../../platform/security.md#secrets) has the rules for short-lived credentials and for the rehearsal of a rotation.
- Restart the process to load a rotated secret. The start validates every setting in the same way, and a rolling restart costs nothing. A reload on a signal is a second path that nobody tests. For a credential that lives only minutes, read its mounted file each time that you open a connection.

### Cryptography

- Use the standard library: `crypto/rand` for random values, `crypto/subtle` for comparison, `crypto/aes` with GCM for encryption.
- `rand.Text()` makes a token. `math/rand` does not.
- Set `MinVersion: tls.VersionTLS12` at least. Never set `InsecureSkipVerify`.

### Audit Records

- Write them at the place that acts: the transport for a refused token, the transport or the use case for a denial and for a change.
- Use `telemetry.AuditLogger`. Its records carry `"stream": "audit"`, and `LOG_LEVEL` does not affect it.
- The logger adds the [source](../../platform/security.md#audit). `telemetry.ClientAddress` reads `X-Forwarded-For` only behind a network in `HTTP_TRUSTED_PROXIES`, because a client can write anything into that header. A failed authentication has no actor, so the source is the only lead.
- Record who, what, on which resource and the result. Do not record the content. See [data-handling.md](../../platform/process/data-handling.md).
- Do not record ordinary reads, unless a regulation demands it.

### Supply Chain

- `make verify` runs `govulncheck`. It reports only vulnerabilities in code that the program reaches.
- Keep the Go patch release current. It is a dependency too.
- Check a new dependency with [framework-selection.md](../decisions/framework-selection.md).
- The release scans, signs and attests the image. See [ci-and-release.md](ci-and-release.md).

### Disclosure

A public service or library has a [SECURITY.md](../templates/security-policy.md) with a private report path. An internal service names an owner in its runbook. Fix in private, release, and then publish.

## Common Mistakes And Forbidden Patterns

- A secret in a build argument. It stays in the image history.
- A comparison of tokens with `==`.
- `pprof` or `expvar` on the public listener.
- An error text of a library in a response.
- `unsafe` without a measured reason.

## Verification And Proof

- A negative test covers each boundary that the change touches: size, path, host or permission.
- `make vuln` passes.
- Search the logs of a failed start and a failed request for the value of a test secret. It must not appear.
