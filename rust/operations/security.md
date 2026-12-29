# Security

Practical hardening rules for Rust services, command line tools, and libraries.

## Default Approach

Safe Rust rules out memory corruption and data races in your code. It does not check authorization, limit a request, or vet a dependency. Spend your effort there.

- Validate every input at the boundary. See [../foundations/data-modeling.md](../foundations/data-modeling.md).
- Deny by default. An unsafe mode needs an explicit setting.
- Keep secrets out of source, logs, errors, and `Debug` output.
- Check dependencies on every build.

### Authentication

[`auth/`](../reference/exampleservice/crates/service/src/auth/mod.rs) verifies JSON Web Tokens against an issuer's key set. Keep these properties if you change it:

- **The key picks the algorithm.** The verifier binds each key to one algorithm when it loads the set. A token cannot ask for `none` or for HMAC with a public key.
- **Every claim is required.** `jsonwebtoken` checks `exp` by default and does not check `nbf`. It does not demand `iss` or `aud` unless you list them in `set_required_spec_claims`. The reference sets all of them.
- **Unknown key ids cannot flood the issuer.** One task owns every refresh, and an unknown key id starts at most one per minute.
- **A known key never waits.** The refresh runs in the background, or an issuer that hangs would stall every request.
- **A caller cannot abort a refresh.** A client that disconnects would otherwise leave new keys unknown.
- **Revoked keys expire.** The cache is refreshed every hour.
- **An issuer outage does not reject known callers at once.** Old keys work for up to 24 hours. After that, `/readyz` fails, because no token can be checked.
- **Keys come over TLS.** Startup rejects a key set URL without `https`, except on loopback.
- **The response never says which check failed.** The log does.

A shared token needs at least 32 random characters. Create one with `openssl rand -hex 32`. Reject a missing, empty, or shorter one at startup.

Compare secrets in constant time with `subtle::ConstantTimeEq`. A normal `==` returns early and leaks the length of the matching prefix.

### Authorization

- Authorize in `core`, at the start of each use case. The caller is a required argument, so no transport can skip the check.
- Scope every query by tenant. A resource of another tenant is "not found", not "forbidden". The second answer confirms that it exists.
- Grant nothing for an unknown role.
- Test each operation with the wrong role and with another tenant.

### Input Boundaries

| Input | Rule |
|---|---|
| request body | limit the size, then parse, then validate |
| file path | join it to a fixed root, call `canonicalize`, and check that the result starts with the root. Prefer an id that you map to a path. `Path::join` with an absolute path replaces the root. |
| outbound URL | allow a fixed list of hosts. Do not follow redirects. Reject private addresses after name resolution. |
| subprocess | `Command::new(program).arg(value)`. Never pass a string to a shell. Put `--` before a value that could start with a dash. |
| SQL | the checked macros or `push_bind`. See [../services/database.md](../services/database.md). |
| archive | limit entries and total size. Reject paths that leave the target folder. |
| regular expression from a user | the `regex` crate runs in linear time. Limit the pattern size too. |

### Secrets

- **Source.** The platform injects them as environment variables or mounted files. The program does not fetch or store them itself.
- **Type.** Hold each one in `secrecy::SecretString`. It prints as redacted and clears its memory on drop.
- **Startup.** Fail when a required secret is missing, and name the key.
- **Rotation.** The default is a rolling restart. If a secret must change without one, read its file again on a schedule. Record the method for each secret in the [runbook](../templates/runbook.md).
- **Build.** Never pass a secret as a build argument. It stays in the image history.
- **Panics and core dumps.** A panic message can hold any formatted value. Turn core dumps off where the process holds keys.

If a secret leaks, rotate it. Deleting the commit is not enough.

### Cryptography

- Use `rustls` for TLS. `deny.toml` bans `openssl-sys` and `native-tls`, so the build has one TLS stack.
- Use `aws-lc-rs` as the only crypto provider. The policy also bans `ring`. Two providers in one build make `rustls` unable to choose a default, and it panics at run time.
- For a FIPS requirement, use the `fips` feature of `aws-lc-rs` and record the validated version.
- Create tokens and keys with the operating system's random source: `rand::rngs::SysRng` or `getrandom`.
- Hash passwords with Argon2id. Use SHA-256 for fingerprints, never for passwords.
- Never write your own cryptography.

### Supply Chain

Every build script and procedural macro runs code on your machine and in CI. Treat a new dependency as code you will execute.

`make deny` runs four checks:

| Check | Fails when |
|---|---|
| advisories | any crate in the graph has a known vulnerability, is unsound or unmaintained, or was yanked |
| licenses | a license is not on the allowed list |
| bans | a banned crate appears, or an adapter crate is used outside its owner |
| sources | a crate comes from an unknown registry or git repository |

- `Cargo.lock` is committed and `--locked` is used everywhere.
- `global-min-publish-age` skips releases younger than a week.
- To accept an advisory, add its id to `deny.toml` with a reason and the condition that removes it. Give it an owner.
- Review the lock file diff, not only the manifest.
- Before you add a crate, follow [../decisions/framework-selection.md](../decisions/framework-selection.md).
- For high-assurance work, record audits with `cargo vet`.

To let a scanner read dependency versions from a shipped binary, build it with `cargo auditable`.

### Audit Logging

Audit records are evidence. They have their own stream, retention, and access rules.

[`audit.rs`](../reference/exampleservice/crates/service/src/http/audit.rs) writes one record for each denied request, each request without a valid token, and each write. It derives the record from the response, so a new route is covered without code in its handler.

- Each record names the actor, tenant, action, resource, outcome, time, and request id.
- A write that a timeout or disconnect cuts short is recorded with outcome `unknown`. It may have committed.
- It never contains the body or a secret.
- It goes to standard error. Logs go to standard output. The log filter cannot turn it off.
- Send it to a store that the service cannot change.

Record reads only where a regulation asks for it.

### Runtime Hardening

- Run as a non-root user on a read-only file system with no capabilities. See [../templates/k8s-deployment.yaml](../templates/k8s-deployment.yaml).
- Use a base image without a shell.
- Give the service a database role that cannot change the schema.
- Allow outbound traffic only to the systems it needs.

### Vulnerability Disclosure

- Every public library and externally reachable service has a `SECURITY.md` from [../templates/security-policy.md](../templates/security-policy.md) with a private way to report.
- Acknowledge a report within the time the policy promises.
- Fix in private, release, and then publish. For a published crate, file an advisory with [RustSec](https://rustsec.org/), so `cargo deny` warns its users. Yank the affected versions.

## Common Mistakes And Forbidden Patterns

- `danger_accept_invalid_certs(true)`.
- `jsonwebtoken::dangerous::insecure_decode` to read a claim "just for logging".
- A `Debug` derive on a struct with a plain `String` password.
- `{error:?}` in a response body.
- An `ignore` entry in `deny.toml` without a reason.
- An authorization check in a handler and none in `core`.
- A security decision based on `X-Forwarded-For` without a trusted proxy.
- `rand::rng()` output shortened to a six-digit code with no limit on attempts.

## Verification And Proof

- `make deny` passes.
- Negative tests cover each claim, each role, and another tenant. See [`auth.rs`](../reference/exampleservice/crates/service/tests/it/auth.rs).
- A test searches output for a known secret value and does not find it.
- A rotation has been carried out in a real environment.
- [../checklists/security-review.md](../checklists/security-review.md) is complete for a sensitive change.

## Where To Go Next

- Personal data: [data-handling.md](data-handling.md)
- ANSSI's [Secure Rust Guidelines](https://anssi-fr.github.io/rust-guide/)
- OWASP's [Secure Coding Practices](https://owasp.org/www-project-secure-coding-practices-quick-reference-guide/)
