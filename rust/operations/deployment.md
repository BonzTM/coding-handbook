# Deployment

Container, rollout, and shutdown rules for a Rust service.

## Default Approach

Build one release binary. Ship it in a small image without a shell. Run it as a non-root user with limits, probes, and enough time to drain.

### Image

[../templates/Dockerfile](../templates/Dockerfile) has two stages. The first compiles with the official `rust` image, pinned to the version in `rust-toolchain.toml`. The second is `gcr.io/distroless/cc-debian13:nonroot`. The three reference images are between 35 and 47 MB.

- Link to glibc by default. The `cc` image contains it, with CA certificates.
- The build and run stages use the same Debian release. A binary built against a newer glibc does not start on an older one.
- For a fully static binary, build for `x86_64-unknown-linux-musl` and use the `static` image. musl's allocator is slow under concurrent load, so add `mimalloc` and measure. Static linking suits command line tools more than servers.
- `.dockerignore` allows a short list of paths and blocks the rest. Secrets and local builds never enter the context.
- The binary is the entrypoint and receives signals directly.

A container build compiles every dependency when any source file changes. If that hurts locally, use BuildKit cache mounts for the registry and `target`. In CI, most of the time goes to the first build in either case.

### Identity

- Tag the image with the release tag. Deploy by digest or by an immutable tag, never `latest`.
- `<binary> --version` prints the version and commit. The startup log repeats them.
- The image labels carry the same values.

### Resources

Rust has no runtime to tune. Three settings matter:

- **Connections.** The largest number of replicas times `DB_MAX_CONNECTIONS` must fit the database's limit, with room for the migration job and operators.
- **CPU.** Tokio starts one worker thread for each CPU that `std::thread::available_parallelism` reports. On Linux that function reads the cgroup quota, so a one-CPU limit gives one worker. Override it with `TOKIO_WORKER_THREADS`.
- **Memory.** There is no garbage collector and no heap setting. Set the limit from the peak of a soak test, with headroom. Set the request near the normal use.

### Configuration And Secrets

Inject both as environment variables or files at run time. Validate a release before the rollout with `<binary> check-config`. See [../foundations/configuration.md](../foundations/configuration.md).

### Database Migrations

A job runs `<binary> migrate` from the new image before the rollout. It uses a role that can change the schema. The pipeline waits for the job and stops if it fails. [../templates/k8s-migration-job.yaml](../templates/k8s-migration-job.yaml) shows the job and the commands. Kubernetes does not allow changes to an existing Job, so its name includes the release. The old version keeps running against the new schema, so follow the expand and contract steps.

### Health Probes

Liveness calls `/livez`. Readiness calls `/readyz`. Make the readiness timeout longer than `DB_ACQUIRE_TIMEOUT`, so the service answers before the probe gives up. For a gRPC service, probe the HTTP port. See [../services/grpc-services.md](../services/grpc-services.md#health-reflection-and-metrics).

### Graceful Shutdown And Termination

A rollout works without errors only if the times fit together:

```text
terminationGracePeriodSeconds  >  preStop delay  +  SHUTDOWN_GRACE
SHUTDOWN_GRACE                 >  longest request or message
```

1. The platform sends SIGTERM and removes the pod from the endpoints at the same time.
2. The `preStop` delay lets load balancers notice before the listener closes.
3. The service stops accepting, finishes its work, and exits with 0.
4. If it takes too long, it exits with a failure. If that also fails, the platform sends SIGKILL.

The steps inside the process are in [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md#graceful-shutdown).

### Command Line Tools

- Build for each target in CI. `cargo-dist` can produce archives, installers, and checksums.
- Build Linux binaries with musl, so they run on any distribution.
- Publish checksums and sign the release.

## Common Mistakes And Forbidden Patterns

- A debug build in production.
- `FROM rust` as the final image.
- A shell-form entrypoint, which hides signals from the process.
- An image built with a different toolchain than CI tested.
- Migrations applied by every replica at startup.
- `USER` set to a name. With `runAsNonRoot`, Kubernetes accepts only a numeric user id.
- A liveness probe that queries the database.
- `SHUTDOWN_GRACE` equal to or longer than the platform's grace period.

## Verification And Proof

```bash
docker build --build-arg COMMIT="$(git rev-parse HEAD)" -t app .
docker run --rm app --version
```

- The image runs as a non-root user with a read-only root file system.
- `docker stop` ends the container with exit code 0 within the grace period.
- A rollout under load shows no failed requests.
- A rollback to the previous image works against the current schema.

## Where To Go Next

- Pipeline: [ci-and-release.md](ci-and-release.md)
- Manifests: [../templates/k8s-deployment.yaml](../templates/k8s-deployment.yaml), [../templates/docker-compose.yml](../templates/docker-compose.yml)
