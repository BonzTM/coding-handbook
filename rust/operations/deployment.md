# Deployment

Image, rollout, and shutdown of a Rust service. The [platform](../../platform/operations.md#kubernetes) owns the Kubernetes rules, ports, and probes.

## Default Approach

Build one release binary. Ship it in a small image without a shell. Run it as a non-root user with limits, probes, and enough time to drain.

### Image

[Dockerfile](../templates/Dockerfile) compiles with the official `rust` image of the version in `rust-toolchain.toml`. The result goes into `gcr.io/distroless/cc-debian13:nonroot`.

- Link to glibc by default. The `cc` image contains it, with CA certificates. Both stages use the same Debian release, because a binary built against a newer glibc does not start on an older one.
- For a fully static binary, build for `x86_64-unknown-linux-musl` and use the `static` image. musl's allocator is slow under concurrent load, so add `mimalloc` and measure. This suits command line tools more than servers.
- `.dockerignore` allows a short list of paths and blocks the rest. Secrets and local builds never enter the context.
- The binary is the entrypoint and receives signals directly. It checks itself with `<binary> healthcheck`, because the image has no shell and no HTTP client.
- A container build compiles every dependency when any source file changes. If that hurts locally, use BuildKit cache mounts for the registry and `target`.

`<binary> --version`, the log, and the image labels carry the version and the commit.

### Resources

- **Connections.** The largest number of replicas times `DB_MAX_CONNECTIONS` must fit the limit of the database, with room for the migration job and operators.
- **CPU.** Tokio starts one worker thread for each CPU that `std::thread::available_parallelism` reports. On Linux, that function reads the cgroup quota. Set a CPU limit, or Tokio starts a worker for each core of the node. `TOKIO_WORKER_THREADS` overrides it.
- **Memory.** There is no garbage collector and no heap setting. Set the limit from the peak of a soak test, with headroom, and the request near the normal use.

### Configuration

Inject settings and secrets at run time. Validate a release before the rollout with `<binary> check-config`. See [configuration.md](../foundations/configuration.md).

### Database Migrations

A job runs `<binary> migrate` from the new image before the rollout. The pipeline waits for it and stops if it fails. [k8s-migrate-job.yaml](../templates/k8s-migrate-job.yaml) shows the job and the commands. The old version keeps running against the new schema, so follow the [expand and contract steps](../foundations/contracts-and-compatibility.md#database-changes).

### Graceful Shutdown And Termination

```text
terminationGracePeriodSeconds  >  SHUTDOWN_DRAIN_DELAY + SHUTDOWN_GRACE + 5 s
SHUTDOWN_GRACE                 >  longest request or message
```

The last 5 seconds close the pool and flush the telemetry. Do not add a `preStop` delay. The service waits by itself, and it reports "not ready" during that time. The steps are in [async-and-cancellation.md](../foundations/async-and-cancellation.md#graceful-shutdown).

### Command Line Tools

- Build for each target in CI. `cargo-dist` can produce archives, installers, and checksums.
- Build Linux binaries with musl, so they run on any distribution.
- Publish checksums and sign the release.

## Common Mistakes And Forbidden Patterns

- A debug build in production, or `FROM rust` as the final image.
- A shell-form entrypoint, which hides signals from the process.
- An image built with a different toolchain than CI tested.
- `USER` set to a name. With `runAsNonRoot`, Kubernetes accepts only a numeric user id.

## Verification And Proof

```bash
docker compose up --build --wait                    # migration, service and health check
docker compose stop service && docker compose ps -a # exit code 0
docker compose down --volumes
```

- A rollout under load shows no failed requests.
- A rollback to the previous image works against the current schema.

Manifests: [k8s-deployment.yaml](../templates/k8s-deployment.yaml), [docker-compose.yml](../templates/docker-compose.yml). Pipeline: [ci-and-release.md](ci-and-release.md).
