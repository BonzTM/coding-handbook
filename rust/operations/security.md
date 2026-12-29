# Security

Hardening rules for Rust services, tools, and libraries. The [security contract](../../platform/security.md) owns tokens, tenants, outbound requests, secrets, and audit fields.

## Default Approach

Safe Rust rules out memory corruption and data races in your code. It does not check authorization, limit a request, or vet a dependency. Spend your effort there.

### Authentication

[`auth/`](../reference/exampleservice/crates/service/src/auth/mod.rs) verifies access tokens. The gRPC service uses the same code. Keep these properties if you change it:

- **The key picks the algorithm.** The verifier binds each key to RS256 or ES256 when it loads the set. A token cannot ask for `none`, or for HMAC with a public key.
- **The type is `at+jwt`.** An ID token can have the same issuer and audience. Only the type tells them apart.
- **Every claim is required.** `jsonwebtoken` checks `exp` by default, but not `nbf`. It does not demand `iss` or `aud` unless `set_required_spec_claims` lists them.
- **One task owns every refresh of the keys.** A known key never waits, an issuer that hangs stalls nobody, and a client that disconnects cannot abort a refresh.
- **An unknown key id starts at most one refresh per minute.** It cannot flood the issuer.
- **Withdrawn keys expire within an hour. An outage does not reject known callers at once.** Old keys work for up to 24 hours. This also bounds the trust in a key that was revoked during the outage. After that, `/readyz` fails.
- **Keys come from the issuer over TLS.** The discovery document must name the configured issuer.
- **The answer never says which check failed.** The log has one of a few fixed reasons.

Compare secrets in constant time with `subtle::ConstantTimeEq`. A normal `==` returns early and leaks the length of the matching prefix.

### Authorization

- Authorize in `core`, at the start of each use case. The caller is a required argument, so no transport can skip the check.
- Check the role in the transport too, before it reads the body. A caller without the role must not learn whether its request is valid. HTTP uses [`authorize.rs`](../reference/exampleservice/crates/service/src/http/authorize.rs), and gRPC starts each method with `permitted`. Both call `Principal::require`, so the rule has one home.
- Scope every query by tenant. A resource of another tenant is "not found", because "forbidden" confirms that it exists.
- An unknown role grants nothing.

### Input Boundaries

Validate every input at the boundary. See [data-modeling.md](../foundations/data-modeling.md).

| Input | Rule |
|---|---|
| file path | join it to a fixed root, call `canonicalize`, and check that the result starts with the root. `Path::join` with an absolute path replaces the root. Prefer an id that you map to a path. |
| URL from a user | check the address in the DNS resolver of the client. See [add-external-client.md](../recipes/add-external-client.md#fetch-a-url-from-a-user). |
| subprocess | `Command::new(program).arg(value)`. Never pass a string to a shell. Put `--` before a value that could start with a dash. |
| SQL | the checked macros or `push_bind`. See [database.md](../services/database.md). |
| archive | limit entries and total size. Reject paths that leave the target folder. |
| regular expression from a user | the `regex` crate runs in linear time. Limit the pattern size too. |

### Secrets

- Hold each one in `secrecy::SecretString`. Reading them is in [configuration.md](../foundations/configuration.md#secrets).
- The default rotation is a rolling restart. If a secret must change without one, read its file again on a schedule. Record the method for each secret in the [runbook](../templates/runbook.md).
- Never pass a secret as a build argument. It stays in the image history.
- Turn core dumps off where the process holds keys.
- If a secret leaks, rotate it. Deleting the commit is not enough.

### Cryptography

- Use `rustls` for TLS. `deny.toml` bans `openssl-sys` and `native-tls`, so the build has one TLS stack.
- Use `aws-lc-rs` as the only crypto provider. The policy also bans `ring`. With two providers, `rustls` cannot choose a default and panics at run time.
- For a FIPS requirement, use the `fips` feature of `aws-lc-rs` and record the validated version.
- Create tokens and keys with the random source of the operating system: `rand::rngs::SysRng` or `getrandom`.
- Hash passwords with Argon2id. Use SHA-256 for fingerprints, never for passwords.
- Never write your own cryptography.

### Supply Chain

Every build script and procedural macro runs code on your machine and in CI. Treat a new dependency as code you will execute, and follow [framework-selection.md](../decisions/framework-selection.md) before you add one.

`make deny` checks four things:

| Check | Fails when |
|---|---|
| advisories | a crate has a known vulnerability, is unsound or unmaintained, or was yanked |
| licenses | a license is not on the allowed list |
| bans | a banned crate appears, or an adapter crate is used outside its owner |
| sources | a crate comes from an unknown registry or git repository |

- `Cargo.lock` is committed, and every command uses `--locked`.
- `global-min-publish-age` skips releases younger than a week. To take a security fix earlier, see [bump-dependency.md](../recipes/bump-dependency.md).
- To accept an advisory, add its id to `deny.toml` with a reason, an owner, and the condition that removes it.
- Review the lock file diff, not only the manifest.
- For high-assurance work, record audits with `cargo vet`. To let a scanner read the versions in a shipped binary, build it with `cargo auditable`.

### Audit Logging

[`http/audit.rs`](../reference/exampleservice/crates/service/src/http/audit.rs) derives a record from the response: one for each write, each denial, and each request without a valid token. A new route is covered without code in its handler. In gRPC, a method is audited unless the contract marks it with `NO_SIDE_EFFECTS`.

A worker writes a record only for a change that it [decides itself](../../platform/security.md#audit). `exampleworker` decides none, because its catalog follows from events. It therefore writes no record.

- The record is written in `Drop`. A write that a timeout or a disconnect cuts short therefore gets the result `unknown`. It may have committed.
- `LOG_LEVEL` does not affect it.
- Record reads only where a regulation asks for it.

### Runtime Hardening

- Run as non-root on a read-only file system without capabilities, in an image without a shell. See [k8s-deployment.yaml](../templates/k8s-deployment.yaml).
- Give the service a database user that cannot change the schema.
- Allow outbound traffic only to the systems it needs.

### Vulnerability Disclosure

- Every public library and externally reachable service has a `SECURITY.md` from [security-policy.md](../templates/security-policy.md) with a private way to report.
- Fix in private, release, and then publish. For a published crate, file an advisory with [RustSec](https://rustsec.org/), so `cargo deny` warns its users. Yank the affected versions.

## Common Mistakes And Forbidden Patterns

- `danger_accept_invalid_certs(true)`.
- `jsonwebtoken::dangerous::insecure_decode` to read a claim "just for logging".
- A `Debug` derive on a struct with a plain `String` password.
- `{error:?}` in a response body.
- An `ignore` entry in `deny.toml` without a reason.
- An authorization check in a handler and none in `core`.
- An extractor that reads the body or a header before the role check.
- `rand::rng()` output shortened to a six-digit code with no limit on attempts.

## Verification And Proof

- `make deny` passes.
- [`auth.rs`](../reference/exampleservice/crates/service/tests/it/auth.rs) has a negative test for each claim, the type, the key, and the algorithm. Others cover each role and another tenant.
- A test searches output for a known secret value and does not find it.
- A rotation has been carried out in a real environment.
- [security-review.md](../checklists/security-review.md) is complete for a sensitive change.

More: ANSSI's [Secure Rust Guidelines](https://anssi-fr.github.io/rust-guide/) and OWASP's [Secure Coding Practices](https://owasp.org/www-project-secure-coding-practices-quick-reference-guide/).
