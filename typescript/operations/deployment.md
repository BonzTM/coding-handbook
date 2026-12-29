# Deployment

How to build, configure and roll out a TypeScript application.

## Default Approach

The [operations contract](../../platform/operations.md) owns ports, probes, deadlines, the Kubernetes settings and the release evidence. This page owns the image and the frontend.

### Image

Copy [the Dockerfile](../templates/Dockerfile).

- Compile with `tsc` in a build stage. Copy `dist/`, the production dependencies and the migrations into the runtime stage.
- Run `node dist/main.js` directly. `npm start` puts npm and a shell between the platform and the application, and both must then forward SIGTERM.
- Run the gate before the image build, not inside it. The gate contacts the advisory service, so a rebuild of an old commit could fail during a rollback.
- Set `NODE_ENV=production` for the libraries and `HTTP_HOST=0.0.0.0` for the listener. A service that listens on loopback looks healthy in its log and answers nobody.
- Use a Debian slim base, a numeric user and a digest. Remove npm from the runtime stage, because the service never runs it and the scan reports its defects. A distroless base also removes the shell. Use Alpine only when every native dependency supports musl.
- Put the version, the revision and the source address in the image labels.
- Put no secret and no environment value in a layer or a build argument.
- Set `--max-old-space-size` below the memory limit. Buffers and stacks use memory outside the heap.

### Kubernetes

Copy [the deployment](../templates/k8s-deployment.yaml) and [the migration Job](../templates/k8s-migration-job.yaml).

1. Set the image digest in both files. Put the version in the Job name.
2. Apply the Job. Wait for it.
3. Apply the deployment.

The application delays its own drain, so the manifest needs no `preStop` hook.

- Set the CPU, memory and storage values from a load test. A read-only root needs a small writable volume for temporary files.
- Inject configuration and secrets at run time.
- Roll out in steps. Define what stops the rollout. The old and the new version run together, so the API, the events, the schema and the cache must fit both.

### Database Users

The [operations contract](../../platform/operations.md#data) requires two users. Create them once for each database, and run `ALTER DEFAULT PRIVILEGES` as the migration user:

```sql
CREATE ROLE migrator LOGIN;
CREATE ROLE app LOGIN;
ALTER SCHEMA public OWNER TO migrator;

SET ROLE migrator;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT USAGE ON SEQUENCES TO app;
```

- On a managed database, the administrator is not a superuser. Run `GRANT migrator TO CURRENT_USER;` before `ALTER SCHEMA`.
- Set the passwords from the secret store. The migration Job and the service both read `DATABASE_URL`. The value of the Job names `migrator`, and the value of the service names `app`. The service never gets the other address.
- [migrate.mjs](../templates/migrate.mjs) stops with a clear message when its user cannot change the schema.
- The privileges apply only to tables that `migrator` creates afterwards. For an older table, run `GRANT` once.
- Compose and the integration tests create both users from [local-users.sql](../reference/exampleservice/database/local-users.sql).

### Local Stack

[docker-compose.yml](../templates/docker-compose.yml) starts the service with PostgreSQL, the [local identity provider](../../platform/local-identity/README.md) and a collector. CI starts the same stack and calls the probes. This proves that the published port answers.

### Frontend

- `vite build` writes the assets. Serve files with a content hash as immutable. Serve `index.html` with `no-cache`.
- Return `index.html` for an unknown path. Return a real 404 for a missing asset and for `/api/`.
- Set the CSP, the other headers and compression where the HTML is served.
- Keep source maps private. Send them to the error service when you need them.
- Keep the assets of the previous release until its HTML is gone.
- Values in `VITE_*` are fixed at build time. Serve a value that differs by environment from the backend.

### Rollback

A rollback names the previous digest and states whether the schema, events and configuration still fit it. It also names every effect that cannot be undone. Do not plan on a down migration. It cannot restore data. Repair forward when a change cannot be reversed.

## Common Mistakes And Forbidden Patterns

- TypeScript source or type stripping in production.
- A listener on `127.0.0.1` inside a container.
- A migration at application start.
- One migration Job name for every release.
- The migration user in the configuration of the service.
- A secret in a build argument or an image layer.
- A long cache time for `index.html`.

## Verification And Proof

- `docker compose up --build --wait` succeeds, and `/livez` and `/readyz` answer on the published port.
- The container handles SIGTERM and exits 0 inside the platform grace.
- The migration applies to an empty database and to the previous schema.
- The image passes the scan and runs as non-root with a read-only root.
- The previous version works against the new schema, events and cache.
- A page address and an unknown asset get the correct answers from the frontend host, with the right cache headers and the CSP.

Related: [project setup](../foundations/project-setup.md), [database](../services/database.md), and [CI and release](ci-and-release.md).
