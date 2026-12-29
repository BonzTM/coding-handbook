# Security

Python rules for trust boundaries, secrets and dependencies.

## Default Approach

[Platform security](../../platform/security.md) owns authentication, claims, roles, tenancy, service identity, secrets and audit. This page owns what is specific to Python.

### Authentication And Authorization

- `AuthenticationMiddleware` checks every request except the probes. `TokenAuthenticator` uses `PyJWT`. See [add authentication](../recipes/add-authentication.md).
- A use case calls `_authorize()` first. The route does not decide.
- `main()` refuses to start with authentication off, unless `APP_ENV` is `development` or `test`.

### Input

- Bound the body before you read it, its size after decompression, and every string, number and list in the model.
- Validate at the adapter. Core receives typed values. A valid value is not an authorized one.
- Prefer an allowlist, as the [OWASP input validation guidance](https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html) recommends.

### Injection

- SQL: SQLAlchemy expressions or bound values. Never an f-string.
- Processes: an argument list, a timeout, `check=True`, bounded output, and `env=` with only the variables that the program needs. Otherwise the child inherits every secret of the service. Never `shell=True` with a value from outside. `shlex.quote()` is not a substitute for an argument list ([OWASP](https://cheatsheetseries.owasp.org/cheatsheets/OS_Command_Injection_Defense_Cheat_Sheet.html)).
- Paths in outbound URLs: quote each segment, and reject `.` and `..`.

### Deserialization And Files

- Never load `pickle`, `marshal` or `yaml.load` data from outside. Use `defusedxml` for XML ([OWASP](https://cheatsheetseries.owasp.org/cheatsheets/XML_External_Entity_Prevention_Cheat_Sheet.html)).
- Never choose a class, a module or a decoder from a name in the input. Use a fixed table.
- Create the file name for an upload yourself. Create the file with mode `0600`, outside every directory that the service serves. Limit its size, allow a short list of types, and check the content, not only the extension.
- Reject a path with a NUL byte. Resolve it and check `is_relative_to()` against the allowed root before you open it. An attacker who can change the directory can still win the race. For a high-risk write, use a private directory.
- Limit the number of members and the total extracted size of every archive. Extract a tar archive with `filter="data"`. Keep the interpreter patched, because this filter had several bypasses.

### Outbound Destinations

[Platform security](../../platform/security.md#outbound-requests) owns the rules. In Python:

- Accept an address only when `ip.is_global` is true and `ip.is_multicast` is false. A list of single checks, such as `is_private`, misses shared address space, where a cloud metadata service can be.
- `httpx2` resolves the name again. To connect to the checked address, put the address into the URL, and set the `Host` header and the `sni_hostname` extension to the name.
- `httpx2` does not follow redirects by default. Keep it so, and follow each one yourself after the check.
- Never send credentials to a new host. The NetworkPolicy is the second barrier.
- The [OWASP SSRF guidance](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html) has the threat model.

### Secrets

- Hold a secret in `SecretStr`. Reveal it where the client is built.
- Print configuration errors with `describe_errors()`. Pydantic's text contains input values.
- `hide_parameters=True` hides only the bound values. The failing row and the input of a parser are also in exception text. [The log formatter](../foundations/errors-and-logging.md#logging) and `Telemetry` remove them.
- Prefer [short-lived credentials](../../platform/security.md#secrets) of the workload.
- Rotate a secret with a rolling restart. A process that reads a changed secret again needs a limit, a failure rule and a runbook entry.
- Use `secrets` for tokens and `hmac.compare_digest()` for comparison. Never use `random`, and never write your own cryptography.

### Audit

`AuditSink` is a port in `core`. The adapter writes to the `audit` logger, which has its own level, and adds the [`source`](observability.md#correlation). A write that is cut off is `unknown`, because it may have happened. Audit a read only when a rule requires it. A record of every read hides the important ones. If a regulation needs guaranteed delivery, write the event in the transaction of the change.

### Supply Chain

- `make audit` checks every locked package. It knows only advisories that name the package. See [ADR 0002](../decisions/0002-httpx2.md) for a case that it missed.
- It does not check the interpreter or the base image. The release scan and the Docker updates cover those.
- An exception names the advisory, the reason, an owner and an end date.
- Enable secret scanning and push protection in the repository settings.
- A public service or package has a `SECURITY.md` from [the template](../templates/security-policy.md), with a private way to report.

## Common Mistakes And Forbidden Patterns

- A route that is public because someone forgot a dependency.
- A tenant that comes from a path, query or header.
- `verify=False` on a client, or `sslmode=require` on a database. Both accept any server.
- A secret in a URL, an argument, an image layer or a log.
- An error body that says why a token failed.

## Verification And Proof

```bash
uv run pytest tests/unit/clients/test_identity.py tests/unit/api/http/test_access.py tests/unit/test_config.py
make audit
```

For each new boundary, test malformed and oversized input, a caller without permission, another tenant, and the attack that fits it: injection, traversal, a private address, a redirect. Plant a secret, and search the logs, traces, audit records and image history for it.

Related: [security review](../checklists/security-review.md), [data handling](../../platform/process/data-handling.md).
