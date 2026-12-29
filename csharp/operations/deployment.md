# Deployment

Build one small image and run it so that it survives the life cycle of the platform. The [operations contract](../../platform/operations.md) sets the ports, probes, deadlines and Kubernetes rules.

## Default Approach

Start from the [Dockerfile](../templates/Dockerfile) and the [manifests](../templates/README.md#template-index). Change this page and those files together.

### Multi-Stage Build

- The SDK image builds, and the chiseled ASP.NET image runs. Both are pinned by digest.
- Copy the project files, the lock files and `.editorconfig` first, and restore in locked mode. A source change then reuses that layer.
- Publish framework-dependent. The runtime is already in the base image. Native AOT and ReadyToRun need an [ADR](../decisions/architecture-decision-records.md) with a measurement.
- Pass `VERSION` without a `v`, and `COMMIT`. The logs, the image labels and the tag then agree.

### Runtime Image

- The chiseled image has no shell and no package manager. It runs as the user 1654.
- The `-extra` variant has ICU and time zones. The plain variant needs `InvariantGlobalization`, which is wrong for text of users ([cross-platform.md](../foundations/cross-platform.md)).
- Write `ENTRYPOINT` in exec form. `dotnet` is then process 1 and receives SIGTERM.
- Mount an `emptyDir` at `/tmp`. The root file system is read-only, and the runtime writes its diagnostic socket there.

### CPU Requirement

WARNING: .NET 11 does not start on an x86 or x64 CPU below x86-64-v2 ([breaking change](https://learn.microsoft.com/dotnet/core/compatibility/jit/11/minimum-hardware-requirements)).

- x86-64-v2 needs SSE4.2, SSSE3, POPCNT and CMPXCHG16B. Precompiled framework code targets x86-64-v3. A v2 CPU runs, but starts more slowly.
- A hypervisor can hide these flags. Check inside the guest: `grep -o -m1 -w -E 'sse4_2|avx2' /proc/cpuinfo`.
- Set the CPU model of the virtual machine to `host` or to x86-64-v2 or later before you upgrade.

### Port And URL Contract

- The image listens on 8080 by default. The manifest sets `ASPNETCORE_URLS` to `http://0.0.0.0:8080` explicitly. That variable replaces `ASPNETCORE_HTTP_PORTS`.
- A gRPC host sets its two listeners in code, from `Server:GrpcPort` and `Server:ProbesPort`.

### Container Runtime Limits

The .NET runtime is container-aware: at startup it reads the cgroup (v1 and v2) memory and CPU limits and sizes the GC and thread pool from them. Unlike Go — where `GOMEMLIMIT`/`GOMAXPROCS` must be set by hand — the defaults are usually right, but only if the container *has* limits. Always set them; a limitless container makes the runtime size itself for the whole node.

- **Memory.** With a container memory limit set, the GC heap hard limit defaults to `max(20 MB, 75% of the limit)`, leaving 25% headroom for stacks, native allocations, and mapped files. As the heap approaches the limit the GC collects more aggressively, and an allocation that would exceed it throws `OutOfMemoryException` instead of waiting for the kernel OOM killer. Override only with a measured reason via `DOTNET_GCHeapHardLimitPercent` or `DOTNET_GCHeapHardLimit` — and note the footgun: these env vars take **hexadecimal** values.
- **GC mode.** ASP.NET Core services default to Server GC, and current runtimes enable DATAS (dynamic adaptation to application sizes) with it, so the heap tracks live data size instead of ballooning to core count — the right default for containers. When the container's CPU limit yields a single logical processor, the runtime falls back to Workstation GC on its own. Keep these defaults; disabling DATAS or forcing a GC mode requires a measured justification in an [ADR](../decisions/architecture-decision-records.md).
- **CPU.** `Environment.ProcessorCount` derives from the cgroup CPU quota (fractional quotas round up), and the thread pool and GC heap count follow it — no `automaxprocs` equivalent needed. `DOTNET_PROCESSOR_COUNT` overrides it when a fractional quota needs an explicit answer. Avoid sub-1-CPU limits for latency-sensitive services; they surface as throttling-induced tail latency, not as errors.

### Secrets And Config Injection

Secrets and environment-specific config reach the container at RUNTIME from the platform; they are never baked into the image.

- Inject secrets as environment variables or files mounted from the orchestrator's secret store (a Kubernetes Secret, a cloud secrets-manager CSI driver, or a Vault agent/sidecar); the image, its layers, and its build args contain NO secret material (see [security.md](security.md)). The specific manager is a [framework-selection](../decisions/framework-selection.md) choice.
- The process reads injected material once at startup through the options pattern with `ValidateOnStart` — fail fast on missing or malformed config, per [../foundations/configuration.md](../foundations/configuration.md). `dotnet user-secrets` is local-dev only and never reaches a container.
- Rotation: the default is a rolling restart that re-runs startup validation; a secret that must rotate without a restart is mounted as a file and read through the configuration reload path. Decide per secret and record it in the [runbook](../templates/runbook.md).
- Per-environment values (staging vs production) come from the manifest and secret store, not from env-specific `appsettings.{Environment}.json` defaults committed with secrets in them.

### Health Probes

The manifest has a startup, a liveness and a readiness probe. [http-services.md](../services/http-services.md#health-endpoints) says what each endpoint checks.

### Graceful Shutdown And Termination

The [deadlines](../../platform/operations.md#deadlines) set the order and the budgets. In .NET:

| Budget | Setting |
|---|---|
| drain delay | `Server:DrainDelay`, which `DrainGate` waits for |
| in-flight work | `Server:InFlightTimeout`. `HostOptions.ShutdownTimeout` is the sum of both. |
| telemetry flush | the exporter timeout. It runs after the host stops. |
| termination grace | `terminationGracePeriodSeconds`, longer than the sum |

- A worker has no drain delay, because nothing routes to it. Its budget is one attempt plus the settlement.
- Do not add a `preStop` sleep. It would repeat the drain delay.

### Windows Dev, Linux Containers

- Production containers are Linux — the chiseled images have no Windows variant, and this handbook does not target Windows containers (an org that mandates them writes an [ADR](../decisions/architecture-decision-records.md)).
- Windows and macOS developers build and run the same Linux images via Docker Desktop (WSL2 on Windows) or an equivalent Linux-VM runtime. That is the dev/prod parity story: `pwsh ./verify.ps1` proves the code on all three OSes, but the container is the production truth, so path casing, line endings, and file-locking differences must be caught before the image — see [../foundations/cross-platform.md](../foundations/cross-platform.md).
- Anything that only reproduces "in the container" is debugged by running the image locally; the local compose stack (below) exists so that path is one command.

### Orchestration

- [docker-compose.yml](../templates/docker-compose.yml) is the local stack.
- [k8s-deployment.yaml](../templates/k8s-deployment.yaml) is the rollout. Size the resources from a load test.
- [k8s-migrate-job.yaml](../templates/k8s-migrate-job.yaml) is the migration of one release.

### Production Migrations

1. Create the Job with `kubectl create`. It gets a new name for each release.
2. Wait for it. Stop the rollout when it fails.
3. Apply the Deployment with the same digest.

Give the Job a database user that may change the schema. Give the application one that may not. The previous version of the application must run against the new schema ([add-migration.md](../recipes/add-migration.md)).

## Common Mistakes And Forbidden Patterns

- Running as root, or undoing the base image's non-root user in the final stage.
- A shell or package manager in the runtime image; a shell-form `ENTRYPOINT` that orphans signal handling and breaks graceful shutdown.
- Self-contained or AOT publish onto an `aspnet` base image — the runtime twice, or an ADR-gated posture adopted by accident.
- Using the plain chiseled image without setting `InvariantGlobalization`, so the service throws `CultureNotFoundException` (or silently mis-sorts user data) at runtime instead of failing the build decision.
- Shipping the whole build context or SDK into the final image; not using a `.dockerignore`.
- Unpinned builder image or `latest` runtime tags, making builds and rollbacks irreproducible.
- No container memory limit, so the GC sizes itself for the node and the pod is the OOM killer's first pick; or overriding `DOTNET_GCHeapHardLimit*` without a measurement (and getting the hex value wrong).
- `ASPNETCORE_URLS` together with `ASPNETCORE_HTTP_PORTS`.
- Liveness probe that checks downstream dependencies, turning a dependency blip into a restart loop.
- `HostOptions.ShutdownTimeout` at its default of 30 seconds, which is the complete termination grace of Kubernetes.
- Auto-migrating on normal startup in production, so concurrent replicas race to apply the schema.

## Verification And Proof

- `docker build` succeeds and `docker run` starts the service, whose log records carry `service`, `version` and `environment`.
- `docker inspect` shows a non-root user and the expected `ENTRYPOINT`; image inspection shows no shell, no SDK — publish output plus base only.
- The stamped informational version matches the image's OCI labels and the VCS tag.
- In the running container, `Environment.ProcessorCount` and the GC heap limit reflect the cgroup limits (the startup log or `dotnet-counters` confirms), not host defaults.
- Liveness and readiness probes return the expected codes; killing a critical dependency flips `/readyz` to not-ready while `/livez` stays up, and traffic drains.
- Send SIGTERM during a slow request. `/readyz` returns 503, a new request in the drain delay succeeds, and the slow request completes.
- The migration Job runs the image with `--migrate`, exits 0, and the Deployment only rolls afterwards.

## Related

- [operations/ci-and-release.md](ci-and-release.md)
- [operations/observability.md](observability.md)
- [operations/resilience.md](resilience.md)
- [operations/operability.md](operability.md)
- [../foundations/configuration.md](../foundations/configuration.md)
- [../foundations/cancellation-and-async.md](../foundations/cancellation-and-async.md)
- [../foundations/cross-platform.md](../foundations/cross-platform.md)
