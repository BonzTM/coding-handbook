# Database

Persistence defaults for services with visible SQL, explicit transactions, and safe migrations. The working example is [`db/`](../reference/exampleservice/crates/service/src/db/) in `exampleservice`.

## Default Approach

- Use PostgreSQL through SQLx.
- Write SQL. Check it at compile time with `query!` and `query_as!`.
- Keep every statement in the storage adapter. `core` sees a trait with domain types.

### Compile-Time Checked Queries

The macros check each statement against the real schema. A renamed column or a wrong type fails the build.

- `.sqlx/` holds the metadata from that check. Commit it. Builds then need no database, because `.cargo/config.toml` sets `SQLX_OFFLINE = "true"`.
- After you change a query or a migration, run `make sqlx-prepare`.
- CI runs `make sqlx-check` against a real server. It fails when the metadata is stale.

Use the function form, `sqlx::query(...)`, only when the statement is built at run time. SQLx 0.9 accepts only string literals there. For anything else you must write `AssertSqlSafe(...)`. Build such statements with `QueryBuilder` and `push_bind`. Treat each `AssertSqlSafe` as a security review item.

### Mapping Rows

- Select the columns you need. Never write `SELECT *`.
- Read a row into a private struct, then convert it through the checked constructors of `core`. A corrupt row fails there and nowhere else.
- Map a violation by the name of its constraint: `refused.constraint() == Some("widgets_tenant_name_key")`. Never compare messages.
- Wrap every other failure in a [`DbFault`](../reference/exampleservice/crates/service/src/db/fault.rs). It keeps the SQLSTATE and the constraint. The text of the server quotes the refused value.
- Tell an outage from a bug. `Unavailable` is for a lost connection, a full pool, and the SQLSTATE classes 08, 40, 53, and 57. It gives 503, and clients repeat the call. Everything else is a `Fault` and gives 500, because a repeat does not help.

### Connection Pool

`PgPool` is a handle. Clone it freely. Never put it in a `Mutex`. Set every limit:

| Setting | Rule |
|---|---|
| `max_connections` | the server's limit, minus a reserve for operators, divided by the number of replicas |
| `acquire_timeout` | shorter than the request timeout, so a full pool fails fast |
| `max_lifetime` | shorter than any proxy's or load balancer's own limit |
| `statement_timeout` | ends a query that has run too long, on the server |
| `lock_timeout` | ends a wait for a lock |

`statement_timeout` matters because a dropped future does not always stop the query on the server.

More connections rarely help. A small pool that stays busy beats a large one that makes the server switch between backends.

WARNING: PgBouncer disconnects a client that sends `statement_timeout` or `lock_timeout` when it connects. If you put `options` in `ignore_startup_parameters`, PgBouncer drops both limits without an error.

Behind PgBouncer in transaction mode:

1. Set the limits on the role: `ALTER ROLE app SET statement_timeout = '5s'` and `ALTER ROLE app SET lock_timeout = '2s'`.
2. Set `DB_LIMITS_FROM=role`. The service then sends no limits. It refuses to start when a session has none.
3. Give the `migrate` command a URL that goes to PostgreSQL directly. Migrations take a session lock, which transaction mode breaks.
4. Keep PgBouncer's [`max_prepared_statements`](https://www.pgbouncer.org/config.html) above zero. SQLx uses prepared statements.

The metric `db.client.connection.count` reports idle and used connections. Alert when idle stays at zero.

### Transactions

- Begin a transaction where several writes must succeed together. Usually that is one method of the store trait.
- Dropping it rolls it back, so `?` is safe. `commit()` is the only explicit step.
- Never call a remote service inside a transaction. It holds locks while it waits. The [outbox relay](eventing-and-messaging.md#publish) is the one exception.
- Keep the store trait at the level of use cases. `create(new)` inserts the widget and its idempotency record together. Two separate methods would let a caller forget one.
- For a read-then-write, use `SELECT ... FOR UPDATE`, or an update that checks a version column. The default isolation level does not protect you.
- With `SERIALIZABLE`, retry on SQLSTATE `40001`.

### Migrations

- Create one with `make migration NAME=<name>`. It writes an up file and a down file.
- Never edit a migration that has run anywhere. SQLx stores its checksum and refuses to start.
- `sqlx::migrate!()` embeds the files in the binary. `<binary> migrate` applies them.
- A job applies migrations before the rollout. The service never does.
- The job has its own database user, which owns the schema. The user of the service cannot change it. Run this once as the migration user, or the service gets "permission denied" on each new table:

  ```sql
  ALTER DEFAULT PRIVILEGES IN SCHEMA public
      GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO orders_app;
  ```

- Follow the expand and contract steps in [../foundations/contracts-and-compatibility.md](../foundations/contracts-and-compatibility.md#database-changes).

Locks cause most migration outages:

- Create an index on a large table with `CREATE INDEX CONCURRENTLY`. It cannot run in a transaction, so put `-- no-transaction` on the first line of the file and only that statement after it.
- An interrupted concurrent build leaves an invalid index behind. Remove it with `DROP INDEX CONCURRENTLY` before you try again.
- Add a constraint as `NOT VALID`, then validate it in a later migration.
- Start a transactional migration with `SET LOCAL lock_timeout = '2s';`. A blocked `ALTER TABLE` blocks every query behind it. Do not set the limit for a concurrent index build, which waits for older transactions by design.
- `migrate` opens its own connection without the service's statement and lock limits. A long index build would otherwise be cancelled.
- `migrate` finishes after a stop signal. PostgreSQL can complete a concurrent index that SQLx has not recorded, and the next run then fails with SQLSTATE 42P07. After a hard stop, check for that index, drop it, and run the job again.
- `sqlx::migrate!` reads the files at compile time. Keep [`build.rs`](../reference/exampleservice/crates/service/build.rs), or Cargo does not notice a new file, and `migrate` reports success without it.

### Tenancy

Every table that holds tenant data has `tenant_id` first in its primary key and indexes. Every statement filters by it. The store trait takes `&TenantId` as an argument, so a query without one does not compile. Use row-level security as a second barrier when the risk justifies it.

### TLS

SQLx uses `sslmode=prefer` by default, which falls back to plaintext without an error. The service refuses to start with another mode than `verify-full` outside development and test. Set `sslrootcert` for a private authority.

### Lists

Write two statements for a list, one for the first page and one after a cursor. A condition such as `$2 IS NULL OR (created_at, id) > ($2, $3)` can get a plan that reads every row of the tenant.

### Purging

Delete old rows in batches with a `LIMIT` in a subquery, until a batch is not full. One large delete holds its locks for a long time and can reach the statement limit each time.

### Outbox

If a write must also publish an event, insert the event into an outbox table in the same transaction. A relay publishes it. See [eventing-and-messaging.md](eventing-and-messaging.md).

## Common Mistakes And Forbidden Patterns

- SQL built with `format!`.
- A repository trait with one method per table operation. It moves transactions into the domain.
- A loop that runs one query per item. Pass an array: `WHERE id = ANY($1)`.
- A pool created for each request.
- `fetch_all` on an unbounded table. Use a limit, or `fetch` as a stream.
- Database tests against SQLite.
- A migration that drops a column the running version still reads.
- Migrations applied by every replica at startup.
- A long transaction that waits for user input or a queue.

## Verification And Proof

```bash
make sqlx-check   # queries match the schema and the committed metadata
make test-db      # behavior against a real server
```

- A test applies, reverts, and reapplies every migration.
- A test runs the same request concurrently and counts the rows.
- `the_migration_user_owns_the_schema` applies the migrations and uses the tables with two different users.
- `EXPLAIN` shows an index scan for each query on a table that grows.

Steps: [add-database-feature.md](../recipes/add-database-feature.md), [add-migration.md](../recipes/add-migration.md).
