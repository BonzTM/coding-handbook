# Deployment

How a Go service becomes an image and how a platform runs it. The values that every language shares, such as probes, budgets and release evidence, are in the [operations contract](../../platform/operations.md).

## Default Approach

The [templates](../templates/README.md) implement this page. Change the template and this page together.

### Image

- Build a static binary with `CGO_ENABLED=0`, `-trimpath` and `-ldflags "-X main.version=..."`.
- Run it on distroless static as user 65532. The image has CA certificates and time zones, but no shell and no package manager.
- Pin each base image by tag and digest. The Dockerfile tag, the `go` line of `go.mod` and CI name the same Go release. An old patch release puts known standard-library vulnerabilities into the binary.
- Start the binary with the exec form of `ENTRYPOINT`. A shell in between does not forward `SIGTERM`.
- Deploy by digest. A tag can move.
- The start record has the version and the commit, so an operator finds the source of a build without a tag.

### Modes Of The Binary

| Command | Use |
|---|---|
| no flag | serve or consume |
| `-migrate` | apply the migrations and exit |
| `-healthcheck` | call `/livez` of the local process and exit 0 or 1 |

The last mode exists because the image has no `curl`. Compose uses it. Kubernetes uses HTTP probes.

### Memory And CPU

- Set `GOMEMLIMIT` to about 90% of the memory limit. The garbage collector then works harder before the kernel kills the process. It is a soft limit, and it does not count memory outside the Go runtime. The other 10% is for that.
- **Do not set `GOMAXPROCS`, and do not add `automaxprocs`.** The runtime reads the CPU limit of the cgroup and follows its changes. A manual value turns that off.
- Set a CPU request. Set a CPU limit only when the platform demands one, because a limit throttles.

### Settings And Secrets

- The manifest sets `HTTP_HOST=0.0.0.0`. The default of the binary is `127.0.0.1`.
- `HTTP_TRUSTED_PROXIES` names the network of the ingress. Without it, each audit record has the address of the ingress.
- Secrets come from the secret store as environment variables or files. They are never in the image, in a build argument or on a command line.
- To rotate a secret, change it in the store and restart the instances. Record the steps in the [runbook](../templates/runbook.md).

### Release Order

Before the first release, create the two [database users](../services/database.md#database-users) with `ALTER DEFAULT PRIVILEGES`. The Job reads the URL of the migration user from the Secret `<app>-migrate`. The Deployment reads the URL of the service user from `<app>`.

1. Create the migration Job with the new digest.
2. Wait until the Job completes.
3. Apply the Deployment with the same digest.
4. Confirm that the instances are ready and that the error rate is stable.

```bash
job="$(kubectl create -f k8s/migrate-job.yaml -o name)"
kubectl wait --for=condition=complete --timeout=10m "$job"
kubectl apply -f k8s/deployment.yaml
kubectl rollout status deployment/<app> --timeout=5m
```

A Job is immutable. A fixed name fails on the second release, and the rollout then runs new code on the old schema. `generateName` avoids that. With Argo CD, make the Job a `PreSync` hook.

The old version runs against the new schema during the rollout, so each migration must be [safe for both](../services/database.md#migrations). For a rollback, apply the previous digest. Do not run a down migration.

### Shutdown

The process does the drain itself, so the manifest needs no `preStop` hook. The order and the budgets are in [context-and-concurrency.md](../foundations/context-and-concurrency.md#shutdown).

## Common Mistakes And Forbidden Patterns

- A migration at the start of the service. Every replica competes for it, and the service user needs rights to change the schema.
- `replicas` in a manifest that a HorizontalPodAutoscaler also controls.
- A liveness probe that checks the database. An outage then restarts every instance.
- A listener that closes at `SIGTERM` while the load balancer still sends requests.
- `latest`, or an image without a digest.

## Verification And Proof

1. Run `docker compose up --build --wait`. It must exit 0.
2. Call `/livez` and `/readyz`. Both must return 200.
3. Stop the database. `/readyz` must return 503 and `/livez` 200.
4. Send `SIGTERM` during a slow request. The request must complete, and the exit code must be 0.
5. Deploy two releases to a test cluster. The second migration Job must run.
