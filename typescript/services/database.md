# Database

PostgreSQL access, transactions, migrations and row parsing.

## Default Approach

Use `pg`, SQL with parameters, Zod for rows, and `node-pg-migrate`. Core owns the port.

### Connections

Copy [pool.ts](../reference/exampleservice/src/db/pool.ts). Composition creates one pool and closes it at the end of the shutdown.

- Set a bounded size and the connection, statement, lock and idle-transaction timeouts from the configuration. `pg` cannot cancel a running statement, so the statement timeout must be shorter than the request deadline.
- Take a client as late as possible. Release it in `finally`.
- The readiness check uses its own pool with one connection. See [probes](../operations/observability.md#probes).

WARNING: Attach an `error` listener to the pool **and** to each client that you check out. Without one, a database restart ends the process, because Node.js treats the event as an uncaught error. The pool listens only to its idle clients. See [node-postgres](https://node-postgres.com/apis/pool#error).

WARNING: `pg` connects without TLS when the URL does not ask for it. Refuse to start when the URL has no `sslmode=verify-full` outside development and test. For a private authority, add `sslrootcert=<path>` to the URL.

### SQL

- Use a placeholder for every value. An identifier cannot be a parameter, so choose it from a list in code.
- Name tables and columns as the [operations contract](../../platform/operations.md#data) says.
- Name the columns. Limit the rows. Read a page with a cursor, as the [HTTP contract](../../platform/http-contract.md#lists) says: the identifier is the last sort column.

### Rows

A row is untrusted. `QueryResult<T>` proves nothing. Keep the SQL, the row schema and the mapper together. See [rows.ts](../reference/exampleservice/src/db/rows.ts).

- Write the schema for the value that the driver returns. `pg` returns a `bigint` and a `numeric` as a string, and a `timestamptz` as a `Date`.
- Handle `null`, arrays and JSON explicitly.
- A row that does not match is an internal error with telemetry. Do not coerce it.

### Transactions

Copy [transaction.ts](../reference/exampleservice/src/db/transaction.ts). A transaction has one client and one business change. Keep it short and pass a repository that belongs to it. Make no remote call inside it. The [outbox relay](eventing-and-messaging.md#publish) is the only exception.

- Check the caller's signal before `COMMIT`, never after it. After `COMMIT` the write exists.
- Do not check the signal after a single `UPDATE` or `DELETE`. It commits by itself.
- Check the signal again after a read. `pg` takes no signal, so a read can end after the deadline.
- When `ROLLBACK` fails or the connection breaks, pass the error to `release()`. The pool then discards the client. Keep the original error as the result.
- A connection that breaks during `COMMIT`, or during a single `UPDATE` or `DELETE`, hides the result. Mark the error, and audit the write as `unknown`.
- Choose the isolation level from the anomaly that you must prevent.
- Retry only a known transient error, a limited number of times, and only when the whole transaction is safe to repeat. Solve external effects first.

### Migrations

`node-pg-migrate` runs as its own deployment step, through [migrate.mjs](../templates/migrate.mjs), never at application start, and with [its own user](../operations/deployment.md#database-users). Write SQL in `migrations/`. Create a file with `npm run migrate:create -- <name>`. Follow [the recipe](../recipes/add-migration.md).

- Spread a breaking change over the four releases of the [operations contract](../../platform/operations.md#data). Copy old rows in bounded, repeatable batches, apart from the migration.
- A destructive change or a long lock needs a measurement with production-size data, a time window, monitoring and a restore plan. A down migration does not bring data back.

### Locks

- For "only one at a time", use `pg_try_advisory_xact_lock`. It returns at once, and it ends with the transaction. See [idempotency.ts](../reference/exampleservice/src/db/idempotency.ts).
- For a work queue whose order does not matter, use `FOR UPDATE SKIP LOCKED`. For the outbox, use the advisory lock.
- Take the time from the injected clock in every query. A mix of `CURRENT_TIMESTAMP` and application time makes expiry tests fail on a later date.

### Query Builders

Start with handwritten SQL. Use Kysely when many queries are composed from parts. An ORM needs an ADR about schema ownership, migrations, generated code, visible queries, speed and the way out. Every rule on this page still applies.

## Common Mistakes And Forbidden Patterns

- A pool or a checked-out client without an `error` listener.
- A database URL that permits plaintext in production.
- `SELECT *`, or a read without a limit.
- A mocked `pg` as proof of a query.

## Verification And Proof

Run these against the pinned PostgreSQL. See [testing.md](../quality/testing.md#postgresql).

- Migrations apply to an empty database and to the previous schema. The previous application version still works.
- A value with SQL syntax stays a value.
- Row tests cover `null`, large integers, numerics, timestamps, JSON and a malformed value.
- A test ends the idle connections, and another ends a connection inside a transaction. The process survives both, and the next query succeeds.
- `sslmode=verify-full` against a server without TLS, or with another authority, fails.
- Transaction tests cover commit, rollback, a conflict and the limit of the retries.
- For a risky change, review the query plan and the locks.

Related: [data modeling](../foundations/data-modeling.md), [deployment](../operations/deployment.md), and [node-postgres transactions](https://node-postgres.com/features/transactions).
