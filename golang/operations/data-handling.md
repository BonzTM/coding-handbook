# Data Handling

How to classify, minimize, protect and delete data.

## Default Approach

### Classification

Give each field a class when you design it.

| Class | Examples | Rule |
|---|---|---|
| public | product names | none |
| internal | counters, internal identifiers | not for outside users |
| confidential | prices, contracts | access by role |
| restricted-PII | name, email, address, health, payment, location | the rules below |

- A field without a class is confidential.
- Note the class in the comment of the column or the struct field.

### Restricted Data

- Collect a field only for a feature that needs it.
- Never put it in a log, a metric, a trace, an error, a URL or an event for a wide audience. Use the identifier of the record.
- Give its type a `LogValue` method that hides the value. A log call with the value as a direct attribute then shows `[redacted]`:

  ```go
  type Email string

  func (Email) LogValue() slog.Value { return slog.StringValue("[redacted]") }
  ```

  It does not run for a value inside a struct or a slice, because the JSON handler encodes those as a whole. Do not log structs. For a type that never goes into a JSON body, add the two other methods of [`Secret`](security.md#secrets).
- Encrypt it in transit and on the disk. Encrypt the field in the application only when the database operator must not read it. Record that in an ADR with the key management.
- Use invented data in tests. Never copy production data to another environment.

### Retention

- Each class has a time limit, and a scheduled job deletes what is older. See [add-scheduled-job.md](../recipes/add-scheduled-job.md).
- Logs and backups have limits too.

### Requests Of A Person

A system with restricted data can do two things for one person: export everything and delete everything.

- List each place: tables, caches, search indexes, files, events, other services.
- Delete in one transaction, and publish an event so that other services delete their copies.
- A backup keeps the data until its limit. Tell the person, and delete again after a restore.
- Keep an audit record of the request without the deleted data.

## Common Mistakes And Forbidden Patterns

- A field that is collected because it may be useful later.
- A soft delete as the answer to a deletion request.
- A debug log of a request body.
- An email address as an identifier or a key.

## Verification And Proof

- A test runs a request with a known name and email, and searches all log lines for them.
- An integration test exports and deletes a person, and finds nothing in each place of the list.
- The deletion job has a test with an old and a new record.
