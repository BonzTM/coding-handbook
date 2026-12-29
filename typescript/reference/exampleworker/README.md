# exampleworker

An event worker that follows the [event contract](../../../platform/events.md). It consumes widget events, keeps a projection, and relays an outbox.

## What It Shows

- A tolerant CloudEvents parser. An unknown attribute or property never rejects a message.
- An inbox that removes duplicates by consumer name, `source` and `id`. A lost acknowledgement costs no attempt.
- Five counted attempts with delayed redelivery, a time limit for each attempt, and three dead-letter classes.
- An outage of the database pauses the consumer. It never uses an attempt and never creates a dead letter.
- An acknowledgement only after the effect or the dead letter is stored.
- Events of one subject in order, and a projection that ignores an older `version`.
- An outbox relay that works alone under a lock, publishes in order, and dead-letters a row that the broker refuses five times.
- Shutdown that stops intake, waits for accepted work, then returns the rest to the broker without the use of an attempt.
- One span, a duration and an outcome for each attempt, and the age of the oldest message, exported over OTLP. The span continues the trace of the publisher.

**The broker is in memory.** It models the contract for tests. Replace it behind `Broker` before you deploy.

With `DATABASE_URL`, the inbox, the outbox, the dead letters and the projection are in PostgreSQL. The effect and the inbox mark share one transaction. Without it, they are in memory too.

## Run It

```bash
npm ci
cp .env.example .env
npm run build
npm start
curl -s localhost:8080/readyz
```

To use PostgreSQL, set `DATABASE_URL` in `.env` to the user `app`, and migrate with the user that owns the schema:

```bash
DATABASE_URL=postgres://migrator:migrator@localhost:5432/app npm run migrate
```

[local-users.sql](database/local-users.sql) creates both users.

## Redrive Dead Letters

Repair the cause first. Then move up to 100 letters back, oldest first:

```bash
npm run build
npm run redrive -- 100
```

In the container, run `node dist/redrive.js 100`. The worker must run, because its relay publishes them. A letter that nobody can read stays in the table, and the log names it.

## Configuration

`src/config/index.ts` is the only module that reads the environment. Shared names come from [operations.md](../../../platform/operations.md#configuration-names).

| Key                                                          | Default                   | Meaning                                                                                        |
| ------------------------------------------------------------ | ------------------------- | ---------------------------------------------------------------------------------------------- |
| `APP_ENV`, `APP_VERSION`                                     | `production`, `0.0.0-dev` | identity in logs and telemetry                                                                 |
| `HTTP_HOST`, `HTTP_PORT`                                     | `127.0.0.1`, `8080`       | probes only                                                                                    |
| `LOG_LEVEL`                                                  | `info`                    |                                                                                                |
| `DATABASE_URL`                                               | none, secret              | needs `sslmode=verify-full` outside development and test; without it, the stores are in memory |
| `CONSUMER_CONCURRENCY`                                       | `4`                       | attempts at the same time, 1 to 32                                                             |
| `OUTBOX_POLL_INTERVAL_MS`, `OUTBOX_BATCH_SIZE`               | `1000`, `100`             | relay pace                                                                                     |
| `DRAIN_DELAY_MS`, `IN_FLIGHT_TIMEOUT_MS`, `CLOSE_TIMEOUT_MS` | `5000`, `15000`, `5000`   | shutdown phases; the total must stay under 30 seconds                                          |
| `OTEL_EXPORTER_OTLP_ENDPOINT`                                | none                      | without it, nothing is exported                                                                |

The retry limits are constants in `src/messaging/retry-policy.ts`, because the platform contract fixes them.

## Verify

```bash
npm run verify             # offline tests, except for npm audit
npm run test:integration   # Docker; tests dist/ as a process and the PostgreSQL stores
```
