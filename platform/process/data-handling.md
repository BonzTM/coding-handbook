# Data Handling

How a project classifies, uses, keeps, exports, deletes and protects data. [security.md](../security.md) owns tenancy, secrets and audit records.

## Default Approach

### Classification

Give a class to each field that crosses a trust boundary or is stored. Do it before you write the schema. Classify the field, not the table, because one user row holds a public ID and a private email address.

| Class | Examples | Handling |
|---|---|---|
| `public` | published product names, public identifiers | anyone can read it. Protect it from changes |
| `internal` | operational data, counters, creation times, internal identifiers | authenticated access. Allowed in logs |
| `confidential` | prices, contracts, business plans, private system data | least privilege, encrypted, not in logs |
| `restricted` | names, email and postal addresses, government IDs, location, financial and health data, credentials | as `confidential`, and never in telemetry. A person can ask for the export and deletion of their data |

- A field without a class is `restricted` if it can identify a person or give access. Otherwise it is `confidential`. To lower a class, give the reason in the pull request. The [review rules](git-workflow.md#review) apply.
- Record the class where the type is defined, or in the inventory.
- Keep an inventory of `confidential` and `restricted` data in `docs/data-inventory.md`. For each dataset, list the fields, class, purpose, legal or contract basis, owner, stores, external processors, readers, retention, export and deletion path. Change it together with the schema.
- Never use an email address as a key or an identifier. It changes, and it then spreads into logs and events.
- Delete a field that has no purpose or no basis. [GDPR Article 6](https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng) lists the legal bases.

### Minimization

- Collect a field only when a feature needs it now. "Useful later" and "for debugging" are not purposes.
- Store the lowest precision that works. Prefer an opaque ID, a coarse value or an anonymized value. When you need only the numbers, keep a total and delete the personal rows. The analysis survives, and the risk does not.
- A new purpose, recipient or derived dataset needs a new review of class, basis and retention. Analytics and model training are new purposes. Consent for one purpose does not cover another.
- Caches, queues, search indexes, telemetry, analytics, backups and test fixtures are stores. The same rules apply to them.

### Access

- Give each application role, operator, support tool, analytics job, backup and export the least access that it needs.
- [security.md](../security.md#audit) requires an audit record for each change. Also record bulk reads, exports, support access and impersonation. Record every read of `restricted` data only when the compliance regime requires it, because ordinary reads hide the important records.
- Bulk endpoints and impersonation need their own role.
- Review who can read `restricted` data on a schedule. Remove access that nobody uses.

### Redaction

Never put a `restricted` value or a secret in a log, metric attribute, span attribute, error message, response error, audit record, URL, cache key, broker message header, source map or browser storage. Never log a request or response body.

- An opaque internal ID can appear in a log, error or audit record. It never appears in a [metric attribute](../operations.md#metrics). The client address appears only where [audit records](../security.md#audit) require it.
- Send an address only to the provider that needs it, for example in the `To` field of a mail. An event carries the ID of the person, not the address.
- Redact in the type or at the log sink, in one place. A rule for each call fails at the call that somebody forgets.
- List the fields that are allowed. A list of forbidden fields misses the next new field.
- An error carries a code and an ID, not the payload: `decode user 42`, not the email address.
- The response type leaves out or masks the field. Do not filter the response later.

| Language | Mechanism |
|---|---|
| Go | log single fields. Never log a struct, slice or map that holds a `restricted` field. A type whose [`LogValue()`](https://pkg.go.dev/log/slog#LogValuer) returns a masked value is a second layer. `slog` calls it only for a direct attribute, so the same value inside a struct or slice appears in full. See [secrets](../../golang/operations/security.md#secrets) |
| C# | a classification attribute on the property and [`Microsoft.Extensions.Compliance.Redaction`](https://learn.microsoft.com/en-us/dotnet/core/extensions/data-redaction): `EnableRedaction()`, `ErasingRedactor` and `[LogProperties]`. A value inside an interpolated message bypasses it. Use `HmacRedactor` only when log lines must stay comparable. Test with the fake redactor from `Microsoft.Extensions.Compliance.Testing`. See [errors and logging](../../csharp/foundations/errors-and-logging.md) |
| Python | a formatter at the log sink that writes only scalar fields and replaces an object with its type name, so that no `repr` leaks. It cannot recognize personal data in a string, so review each `extra` field. `SecretStr` masks only its own display. See [errors and logging](../../python/foundations/errors-and-logging.md) |
| TypeScript | log an object that a mapping function builds from the allowed fields. The Pino [`redact`](https://github.com/pinojs/pino/blob/main/docs/redaction.md) option is a second layer, because it masks only the paths that you list. See [errors and logging](../../typescript/foundations/errors-and-logging.md) |
| Rust | a type with a masked `Debug` and no `Display`, such as `secrecy::SecretString`. Use `#[instrument(skip_all)]`, because the macro [records every argument](https://docs.rs/tracing/latest/tracing/attr.instrument.html) by default. See [errors and logging](../../rust/foundations/errors-and-logging.md) |

### Retention And Deletion

| Data | Kept until |
|---|---|
| logs, metrics and traces | 90 days |
| audit records | one year, or the period of the regime |
| backups | 30 days |
| business record, for example an order | its stated purpose or legal period ends. It never expires by default |
| personal fields, also inside a business record | the purpose ends or the person asks, whichever is first |
| fields that a law requires | the legal period ends, also when the person asks for deletion ([GDPR Article 17(3)(b)](https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng)). Keep only the fields that the law names. Tell the person which data you keep and why |

These numbers are start values to tune. Record the time for each dataset in the inventory. If nobody says when a purpose or legal period ends, delete only on request, and list the missing period first under `Assumptions`. A wrong guess destroys data.

- Delete the personal fields. When the rest of the record must stay, anonymize them so that nobody can restore them. An order keeps its items and amounts and loses the customer.
- Enforce each time with a scheduled job, a dropped partition or a TTL. A job works in batches, can resume, can repeat without harm, and reports metrics and failures.
- Use the same code for expiry and for a request to delete.
- Deletion reaches each store in the inventory: primary tables, replicas, derived tables, caches, indexes, objects, queues, dead letters, event logs, analytics copies and external processors. A soft delete is not a deletion. Publish an event, so that other services delete their copies.
- For a request to delete or export, authorize the caller, write an audit record without the deleted data, and return a result that can be checked. Finish within 30 days, or sooner if the project promises it. GDPR Article 12(3) allows one month. A partial failure is visible and retries.
- Never edit a backup. Let it expire, and delete the data again after a restore. Tell the person how long backups live. Never promise immediate deletion from them.
- Keep a deletion marker only when a replay or restore could bring the data back. It holds an opaque ID and nothing else.
- Record a legal hold separately. It stops the expiry of the data that it names.

### Export

- Authenticate the caller and authorize the request. Include all data of that person, and no data of another tenant or internal field.
- Use a documented, versioned, machine-readable format from one consistent snapshot. Use safe file names.
- Limit the size and time. Run a large export as a job with a rate limit and a cancel function.
- Deliver through an unguessable link that expires and checks authorization. Encrypt the file. Never send `restricted` data by email. Audit the creation and the download.
- In a spreadsheet file, neutralize cells that start a formula. See [CSV injection](https://community.owasp.org/attacks/CSV_Injection). Test for path traversal and unsafe archives.

### Encryption

- Use TLS on every hop that carries `confidential` or `restricted` data, including calls between services and to the [database](../operations.md#data).
- TLS can end at the ingress or a mesh sidecar only if the network behind it is encrypted or controlled. Document where it ends. Plaintext on a shared network is a defect.
- Encrypt storage at rest through the platform.
- Encrypt single fields in the application only when the storage operator must not read them. This needs an [ADR](decision-records.md) with the key hierarchy, rotation, recovery and the effect on search.
- Keys follow the rules for [secrets](../security.md#secrets).
- Encryption does not replace authorization, minimization or deletion.

### Backups

- A backup has the class, access rules, encryption, region, retention and audit of its source.
- State how much data you can lose (RPO) and how long a restore can take (RTO). [Spec intake](spec-intake.md#data) has the start values. Test the restore in an isolated environment, once before the first release and then [on a schedule](../operations.md#data).
- After a restore and before traffic, repeat the deletions, revoke the credentials that were revoked since the backup, and compare effects in external systems. Otherwise deleted data and old access return.

### Test Data

- Production data never enters fixtures, snapshots, local databases, demos, screenshots, tickets or lower environments. Generate synthetic data that keeps the edge cases.
- The only exception is irreversibly anonymized data from a documented, approved process, with access control and an end date. Tokens with a lookup table are not anonymous.
- Test output follows the same rules. CI logs never print rows, bodies, settings or environment variables.

## Verification And Proof

- Compare the inventory with the tables, response types, events, caches, telemetry and backups.
- Send recognizable fake personal data and a fake secret through the system. Search the logs, traces, metrics, errors, audit records, CI output and image. Confirm that neither appears.
- Test the redaction with nested objects, exceptions and unknown types.
- Run the expiry job at the exact limit, twice, and after an interruption.
- Delete the data of one person. Confirm the result in each store, after a partial failure, and after a restore.
- Export the data of one person. Confirm that the export is complete, holds no internal field, expires and stays inside its size limit.
- Call reads, writes, bulk endpoints and exports as another tenant and without the role. Confirm that each one refuses.
- Confirm that the audit store holds a record for the deletion and the export.
- Confirm the TLS and storage encryption settings in the deployed environment.
- Confirm that the restore test met its limits for lost data and time.
