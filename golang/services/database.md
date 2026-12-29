# Database

How a Go service uses PostgreSQL. Table names, columns and data ownership are in the [operations contract](../../platform/operations.md#data) and the [suite contract](../../platform/suite.md#data-ownership).

## Default Approach

- Use `database/sql` with the `pgx` driver, and generate the query code with `sqlc`. You write SQL, and the compiler checks its use.
- SQL, migrations, transactions and driver errors stay in `internal/db`. The package returns domain types and domain errors. [driver_error.go](../reference/exampleservice/internal/db/driver_error.go) replaces the text of every other error, because it can quote a value.
- Copy [internal/db](../reference/exampleservice/internal/db/) and [sqlc.yaml](../reference/exampleservice/sqlc.yaml).
- Commit the generated code. `make gen-check` fails when it is stale.

### Pool

Set all four limits. The default pool has no upper limit, so one busy instance can take every connection of the server, and all other services fail.

| Limit | Rule |
|---|---|
| `SetMaxOpenConns` | server capacity divided by the number of instances, minus a reserve for migrations, people and one check connection for each instance |
| `SetMaxIdleConns` | the same value, or connections open and close under load |
| `SetConnMaxLifetime` | shorter than the timeout of a proxy or load balancer, so connections move after a failover |
| `SetConnMaxIdleTime` | a few minutes, so the pool shrinks |

- Set `statement_timeout` to the request deadline. A query then ends even when the client does not cancel it.
- A worker needs a connection for each parallel message, one for the relay, and one for the metrics and the purge.
- `/readyz` does not use this pool. `db.OpenCheck` has [a connection of its own](../operations/observability.md#readiness).
- Export the pool metrics. An exhausted pool shows as slow requests and timeouts, not as database errors. Look at the wait time first.

### Encryption

Outside development and test, `DATABASE_URL` needs `sslmode=verify-full`. `internal/config` refuses a weaker mode. The default of `pgx` is `prefer`, and it falls back to plaintext without an error. For a private certificate authority, mount its file and add `sslrootcert=<file>`.

### Transactions

- The method that knows the unit of work owns the transaction. A caller passes a function and gets a small interface to write with. See `Execute` in [postgres.go](../reference/exampleservice/internal/db/postgres.go).
- Roll back with `defer`. After a commit the rollback does nothing.
- Make no network call in a transaction. The outbox relay is the exception, because its publish must happen before its delete.
- Two transactions that update the same rows need the same lock order.
- A serialization failure or a deadlock is transient. Retry the complete transaction or let the caller retry.

### Migrations

[goose](https://github.com/pressly/goose) runs the SQL files that the binary embeds. The `-migrate` mode applies them before a rollout. See [deployment.md](../operations/deployment.md#release-order) and [add-migration.md](../recipes/add-migration.md).

- **The previous version of the application runs against the new schema during every rollout.** A breaking change takes [four releases](../../platform/operations.md#data).
- Never change a migration that ran anywhere outside your machine. Add a new one.
- Set `lock_timeout` for migrations. A blocked `ALTER TABLE` blocks every later query on the table. The migration pool of the reference sets five seconds. A failed Job retries.
- `CREATE INDEX CONCURRENTLY` cannot run in a transaction. Put it alone in a file with `-- +goose NO TRANSACTION`. If it fails, drop the invalid index before you try again.
- A down migration is for development. In production, roll forward. A down migration cannot bring back dropped data. Only a restore can.

### Database Users

The migration user owns the schema. The service user can only read and write rows. Create both once, as an administrator:

```sql
CREATE ROLE orders_migrate LOGIN;
CREATE ROLE orders_app LOGIN;
ALTER SCHEMA public OWNER TO orders_migrate;
GRANT USAGE ON SCHEMA public TO orders_app;
ALTER DEFAULT PRIVILEGES FOR ROLE orders_migrate IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO orders_app;
ALTER DEFAULT PRIVILEGES FOR ROLE orders_migrate IN SCHEMA public
  GRANT USAGE ON SEQUENCES TO orders_app;
```

Without the default privileges, the service gets "permission denied" on each new table. They cover only later tables, so grant the rights on existing tables too: `GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO orders_app`.

### Backup

A backup counts after a restore. Schedule the restore test, and record its date and duration in the [runbook](../templates/runbook.md).

## Common Mistakes And Forbidden Patterns

- A driver error or `sql.ErrNoRows` outside `internal/db`.
- SQL that a program joins from strings. Use parameters, and an allowlist for names.
- A drop, a rename or a new `NOT NULL` while a running version still reads or writes the old shape.
- A write to the database and a publish to a broker without an outbox.
- A test with a mock of SQL. It proves nothing about the query.

## Verification And Proof

- `make integration` runs each test in its own schema on a real server, with a migration user and a service user. It covers the queries, the constraints, a rollback and two transactions at the same time.
- `TestReadinessWithAFullPool` holds every connection of the pool. The instance stays ready. Then it cuts or silences the database, and the instance is not ready.
- A test applies every migration to an empty schema.
- Before a release, apply the new migrations and run the tests of the previous version.
