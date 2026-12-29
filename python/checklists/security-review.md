# Security Review Checklist

Gate for a new trust boundary, login, permission, secret, parser, file or process operation, outbound client, dependency or build change. [Security](../operations/security.md) has the rules.

## Input And Boundaries

- [ ] Every boundary limits the size and parses into a typed model before `core` runs.
- [ ] [Platform security](../../platform/security.md) is met: every token check has a deny test, the use case checks the role, and another tenant gets 404.
- [ ] SQL values are bound. Dynamic names come from a fixed table.
- [ ] A subprocess gets an argument list, a timeout, a checked exit and bounded output. No `shell=True` with data.
- [ ] No `pickle` or unsafe YAML crosses a boundary. XML uses `defusedxml`.
- [ ] Paths stay below their root. Tests cover absolute paths, `..`, links, archives and encodings.
- [ ] An outbound client fixes the scheme, host and port, and refuses private addresses, redirects to other hosts and forwarded credentials.
- [ ] The database connection verifies the server outside development.

## Secrets

- [ ] A secret comes from the platform at run time.
- [ ] A missing or invalid secret stops the start and shows only the key name.
- [ ] The rotation is written down and was tried.
- [ ] Tokens come from `secrets`. Cryptography comes from a maintained library.

## Audit And Data

- [ ] Authentication failures, denials and changes produce an audit record with identifiers only.
- [ ] The behavior of a lost audit record is a decision. The records are not lost silently.
- [ ] Each new field and store has a class, a minimum, a retention time, deletion, export, encryption in transit and synthetic test data.

## Supply Chain

- [ ] [The approval questions](../decisions/framework-selection.md#approval-questions) are answered for each new package, and the lock diff is understood.
- [ ] `make audit` is clean, or an exception names the advisory, the exposure, a compensating control, an owner and an end date.
- [ ] Actions and images are pinned by digest. Code of a pull request gets no secrets and cannot publish.
- [ ] `SECURITY.md` names a private way to report.

## Verification

```bash
make verify
uv run pytest tests/unit/clients/test_identity.py tests/unit/api/http/test_access.py tests/unit/test_config.py
```

- [ ] Negative tests reject malformed and oversized input, missing permission, injection, unsafe decoding, traversal and forbidden destinations.
- [ ] A planted secret is absent from logs, traces, metrics, audit records, errors, the wheel and the image history.
