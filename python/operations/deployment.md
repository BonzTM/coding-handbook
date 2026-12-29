# Deployment

Container image, Kubernetes objects and rollout of a Python service.

## Default Approach

Copy the [Dockerfile](../reference/exampleservice/Dockerfile) and [.dockerignore](../reference/exampleservice/.dockerignore) of the reference, and the Kubernetes [Deployment](../templates/k8s-deployment.yaml) and [migration Job](../templates/k8s-migrate-job.yaml) templates. [Platform operations](../../platform/operations.md#kubernetes) owns the requirements.

### Image

- The builder installs dependencies in one layer and the application in the next, with `uv sync --frozen --no-dev --no-editable`.
- The runtime stage gets only the virtual environment and the Alembic files. It has no uv, compiler, tests or source tree.
- Root owns the files. The process runs as user 10001 with a read-only filesystem. If the service writes temporary files, mount a bounded `emptyDir` at `/tmp`.
- Pin every base image by tag and digest. Dependabot updates both.
- Install an operating system package only when a locked dependency needs it.
- Stay on the Debian slim image. Some Python packages have no wheels for musl.
- BuildKit is necessary for the cache mounts. Pass a private index token as a BuildKit secret, never as a build argument.
- `UV_PYTHON_DOWNLOADS=0` makes uv use the interpreter of the image. `UV_LINK_MODE=copy` is necessary because the cache is on another filesystem.
- The labels carry the source, the commit and the version. The release workflow sets them.

### Process

One uvicorn process runs in one container. The platform adds replicas. `main()` sets the host, port, timeouts and shutdown budgets from settings. Do not use `--reload`. Do not use `--workers`: the admission limit, the drain state, the key cache and the pool exist once in each process, so workers multiply the limits, and a probe sees only one of them. See [ADR 0003](../decisions/0003-one-process-standard-loop.md).

### Shutdown

The defaults are 5 seconds of drain delay, 15 seconds for accepted requests and 5 seconds to close. That is below the 30 seconds in the manifest. If you change one, keep the sum below the grace period. The readiness probe runs every 2 seconds, so the endpoint leaves the Service during the delay.

### Capacity

- Set requests and limits from a load test. A process over its memory limit is killed. A process at its CPU limit is throttled, and its event loop stops for that time, so watch throttling.
- Leave memory for buffers, native packages and bursts. The Python heap is not the whole process.
- Scale on a signal that follows load. A new replica must not overload the database.
- If memory grows without end, find the cause. A restart after a number of requests is a temporary measure with an owner.
- `maxReplicas` times (`DATABASE_POOL_SIZE` + 1) must fit the database. The extra connection is for the readiness check.

### Migrations

1. Apply the Job with the name of this release and its image digest.
2. Wait: `kubectl wait --for=condition=complete job/<name> --timeout=600s`.
3. If it fails, stop. The old version still runs.
4. Apply the Deployment.

The Job uses its own database user, which can change the schema. The application user cannot. A new table belongs to the user of the Job, and nobody else [can use it](https://www.postgresql.org/docs/current/ddl-priv.html). The integration tests use two users for this reason. Run this once as the user of the Job, or the first query after the rollout fails:

```sql
ALTER DEFAULT PRIVILEGES IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO <application-user>;
```

### Rollback

Apply the previous digest. [The four-release order](../../platform/operations.md#data) keeps the schema compatible with it, until the last release drops the old shape. Do not downgrade the schema in an incident.

## Common Mistakes And Forbidden Patterns

- `latest`, or a tag without a digest, in a manifest.
- A migration at application start.
- A liveness probe that calls the database.
- `HTTP_TRUSTED_PROXIES` that is not set behind a gateway. Every audit record then names the gateway.
- `HTTP_HOST` that is not set, so that the container listens only on loopback.
- A secret in a build argument.

## Verification And Proof

```bash
docker compose up --build --wait
curl --fail http://127.0.0.1:8080/livez http://127.0.0.1:8080/readyz
docker compose stop postgres     # /readyz gives 503, /livez gives 200
docker compose down --volumes
```

`tests/unit/test_server.py` proves the drain order. On the cluster, run a rollout under load and confirm that no request fails.

Related: [CI and release](ci-and-release.md), [operability](../../platform/process/operability.md).
