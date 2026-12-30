# Security

How to keep a Go service hard to attack. Tokens and permissions are in [identity-and-access.md](identity-and-access.md). Shared rules are in the [security contract](../../platform/security.md).

## Default Approach

### Untrusted Input

- Parse at the boundary into a typed value. Limit its size before you read it.
- **Files:** open a user-supplied path with [`os.Root`](https://pkg.go.dev/os#Root). It refuses every path that leaves the directory, also through a symbolic link. `filepath.Clean` alone does not.
- **Archives:** limit the number of entries and the total unpacked size. Write through `os.Root`.
- **SQL:** use parameters. A column name from the user must come from an allowlist.
- **Commands:** pass arguments to `exec.CommandContext` as a list. Never start a shell. Put `--` before a user value.
- **Outbound URLs:** follow the [platform rules](../../platform/security.md#outbound-requests). [A URL from a user](#a-url-from-a-user) shows the check in Go.
- **HTML:** use `html/template`. See [web-apps.md](../services/web-apps.md).

### A URL From A User

`net.Dialer.Control` runs after the name lookup and before the connection, for each address that the dialer tries. It sees exactly the address that the socket will use, so a second lookup cannot replace it.

```go
// special holds networks that the methods of netip.Addr do not name.
var special = []netip.Prefix{
	netip.MustParsePrefix("0.0.0.0/8"),     // this host
	netip.MustParsePrefix("100.64.0.0/10"), // shared address space of providers and clusters
	netip.MustParsePrefix("192.0.0.0/24"),
	netip.MustParsePrefix("198.18.0.0/15"),
	netip.MustParsePrefix("240.0.0.0/4"),
	netip.MustParsePrefix("64:ff9b::/96"), // these three can carry an IPv4 address
	netip.MustParsePrefix("64:ff9b:1::/48"),
	netip.MustParsePrefix("2002::/16"),
}

func publicOnly(_, address string, _ syscall.RawConn) error {
	target, err := netip.ParseAddrPort(address)
	if err != nil {
		return errors.New("the address is not valid")
	}
	addr := target.Addr().Unmap() // ::ffff:127.0.0.1 is 127.0.0.1
	isSpecial := slices.ContainsFunc(special, func(p netip.Prefix) bool { return p.Contains(addr) })
	if target.Port() != 443 || !addr.IsGlobalUnicast() || addr.IsPrivate() || isSpecial {
		return errors.New("the address is not public")
	}
	return nil
}

func newUserURLClient() *http.Client {
	dialer := &net.Dialer{Timeout: 3 * time.Second, Control: publicOnly}
	return &http.Client{
		Timeout:       10 * time.Second,
		Transport:     &http.Transport{DialContext: dialer.DialContext, TLSHandshakeTimeout: 3 * time.Second},
		CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse },
	}
}
```

- `IsGlobalUnicast` is false for loopback, link-local, multicast and unspecified addresses, in IPv4 and IPv6. It is **true** for private ones, so the check needs `IsPrivate` too.
- The transport has no `Proxy`. With one, `Control` sees only the address of the proxy. A clone of `http.DefaultTransport` reads the proxy from the environment.
- Accept only the scheme `https` before the call. Limit the body with `http.MaxBytesReader`.
- Test the function with a table: `127.0.0.1`, `::1`, `10.0.0.1`, `fd00::1`, `169.254.169.254`, `fe80::1`, `0.0.0.0`, `::`, `224.0.0.1`, `ff02::1`, `::ffff:127.0.0.1`, `64:ff9b::7f00:1`, and one public address of each family that must pass.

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

- `make verify` runs `govulncheck`. It reports only vulnerabilities in code that the program reaches. It skips the standard library, without an error, for a Go version with a suffix such as `go1.27.5-X:nodwarf5`. The target therefore passes the version without the suffix.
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
