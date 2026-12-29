# Database

PostgreSQL through SQLAlchemy async and `asyncpg`, with Alembic migrations.

## Default Approach

[The reference](../reference/exampleservice/) proves this page: engine, tables, repository, idempotency, migration and an integration suite. [Platform data rules](../../platform/operations.md#data) own names and the migration order.

### Layout

```text
src/<app>/db/
  engine.py        # driver_options(), create_engine(), create_sessions(), transaction(), ping()
  tables.py        # typed mappings and constraint names
  orders.py        # one repository for one aggregate
  idempotency.py   # claims, stored responses, retention
alembic.ini  alembic/env.py  alembic/versions/
```

### Engine

- `main.py` creates one engine for the requests, and `probe_engine` with one connection for `ping()`. A check through the pool of the requests makes a busy replica fail `/readyz`. Both are disposed last.
- Install `sqlalchemy[asyncio]`. Without the extra, `greenlet` is absent and the first query fails.
- `DATABASE_URL` has the suite-wide form `postgresql://...?sslmode=...`. `driver_options()` translates it, because SQLAlchemy needs the driver name and passes `sslmode` to a driver that rejects it.
- [TLS that verifies the server](../../platform/operations.md#data) is mandatory outside development. `DatabaseSettings` stops the start of the service and of the migration for a weaker mode.
- `driver_options()` gives `asyncpg` an SSL context for `verify-full`. It trusts the certificates of the operating system, or the file in `sslrootcert`. The `verify-full` of `asyncpg` itself reads `PGSSLROOTCERT` or `~/.postgresql/root.crt`, not the certificates of the system.
- Set `hide_parameters=True`. SQLAlchemy errors otherwise contain the values.

### Waits

| Wait | Setting |
|---|---|
| new connection | `asyncpg` `timeout` |
| free connection in the pool | `pool_timeout` |
| one statement | `statement_timeout` on the server, and a slightly longer `command_timeout` |
| idle open transaction | `idle_in_transaction_session_timeout` |

`max_overflow` is 0, so `pool_size` is the true limit. Each process has one more connection for [the readiness check](../../platform/operations.md#probes). The number of connections of a process times the maximum number of replicas must stay below the connection limit of the server, with room for migrations and operators. Prove a change of the pool with a load test.

Watch the connections in use, the wait for a connection, query time and the age of the oldest transaction.

The deadline of the request still wins. It cancels the statement.

Do not put a second pool in front without counting its connections. With PgBouncer in transaction mode, test prepared statements and advisory locks first. Session settings do not survive there.

### Sessions And Transactions

- `create_sessions()` sets `expire_on_commit=False`. With the default, reading an attribute after a commit starts a query and raises `MissingGreenlet`.
- A repository method opens one `transaction()`. It commits on success and rolls back on an error or a cancellation.
- `transaction()` maps a lost connection, a full pool, a deadlock and a timeout to `DependencyUnavailableError`. The class does not prove an outage. A worker calls `ping()` to find out.
- A repository method flushes when it needs a generated value. It does not commit twice.
- If one use case changes two aggregates, give it one repository method or a unit-of-work port. Two transactions are two outcomes.
- Lock rows in one fixed order. Use the weakest lock or isolation level that proves the rule.
- Map an expected constraint or serialization failure to a core exception in the repository, with `from error`.
- An `AsyncSession` belongs to one task. Do not share it in a task group.
- No network call, event publication or long calculation happens in a transaction. Write an outbox row instead. [The relay](eventing-and-messaging.md#publish) is the only exception.

### Queries

- Use typed `Mapped[]` tables, or SQLAlchemy Core for a module that is mostly SQL. Do not mix the two in one repository.
- Build statements with SQLAlchemy expressions or `text()` with bound values. Map a dynamic column name through a fixed table.
- Filter every query on tenant data by tenant.
- Give every list a limit and a stable order. `list_newest()` pages by UUIDv7.
- Load a relationship with `selectinload()` or `joinedload()`. Set `lazy="raise"` on the mapping.
- Select only what you need. Read the plan of a frequent query on realistic data.
- Map rows to core values inside the repository. A row that leaves it can start a query later.

### Ports

A port serves one use case or aggregate, in domain terms. It is not a generic create, read, update and delete base class. A fake proves the use case. Only PostgreSQL proves the SQL.

### Migrations

- `alembic/env.py` uses the same metadata and URL as the application. It needs only `DATABASE_URL`.
- It sets `lock_timeout` for the session, so that a blocked migration fails and does not queue traffic behind it. `SET LOCAL` is not enough, because an autocommit block ends its transaction.
- Alembic takes no lock. Run one migration at a time.
- The migration Job runs `alembic upgrade head` from the release image. The application never migrates at start.
- Alembic writes a candidate. Review every operation, because it does not detect everything.
- A breaking change takes [four releases](../../platform/operations.md#data).
- Readiness checks the connection, not the schema. The Job runs first, and a failed Job stops the rollout.
- A backfill runs in small batches, can restart, and reports progress. Keep it out of a revision when the table is large.
- Downgrade only when it is safe. Otherwise recover with a forward fix or a restore.

### Tenancy

Rows carry `tenant_id`, and repositories filter by it. PostgreSQL row-level security as a second barrier, or a database for each tenant, needs an ADR.

## Common Mistakes And Forbidden Patterns

- An engine or session in a global or a context variable.
- A lazy relationship, or a query for each row of a list.
- A pool that is sized for one pod and not for all replicas.
- A commit inside a helper.
- SQLite or a mock as proof of SQL.
- An applied revision that someone edited.
- A breaking schema change and the code that needs it in one release.

## Verification And Proof

```bash
make test-integration
```

The suite starts PostgreSQL from the image in `docker-compose.yml`, applies the migrations as another user, and runs each test on empty tables. For new SQL, prove the round trip, another tenant, a constraint failure, a rollback and the query plan.

Related: [add database feature](../recipes/add-database-feature.md), [add migration](../recipes/add-migration.md), [testing](../quality/testing.md).
