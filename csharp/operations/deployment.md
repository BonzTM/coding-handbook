# Deployment

Build one small image and run it so that it survives the life cycle of the platform. The [operations contract](../../platform/operations.md) sets the ports, probes, deadlines and Kubernetes rules.

## Default Approach

Start from the [Dockerfile](../templates/Dockerfile) and the [manifests](../templates/README.md#template-index). Change this page and those files together.

### Multi-Stage Build

- The SDK image builds, and the chiseled ASP.NET image runs. Both are pinned by digest. Never use `latest`.
- Copy the project files, the lock files and `.editorconfig` first, and restore in locked mode. A source change then reuses that layer.
- Publish framework-dependent. The runtime is already in the base image, so a self-contained build ships it twice. Native AOT and ReadyToRun change trimming, reflection and diagnosis. They need an [ADR](../../platform/process/decision-records.md) with a measurement.
- Pass `VERSION` without a `v`, and `COMMIT`. The logs, the image labels and the tag then agree.
- Keep `.dockerignore`. Copy only the publish output into the last stage: no source, no package cache, no SDK.

### Runtime Image

- The chiseled image has no shell and no package manager. It runs as the user 1654. Keep that user. On another image, write `USER $APP_UID`.
- The `-extra` variant has ICU and time zones. The plain variant needs `InvariantGlobalization`, or the service fails with `CultureNotFoundException`. Choose the plain variant only for a service without text of users, and write it into the README ([cross-platform.md](../foundations/cross-platform.md)).
- Write `ENTRYPOINT` in exec form. `dotnet` is then process 1 and receives SIGTERM. The shell form gives the signal to the shell.
- Mount an `emptyDir` at `/tmp`. The root file system is read-only, and the runtime writes its diagnostic socket there.

### CPU Requirement

WARNING: .NET 11 does not start on an x86 or x64 CPU below x86-64-v2 ([breaking change](https://learn.microsoft.com/dotnet/core/compatibility/jit/11/minimum-hardware-requirements)).

- x86-64-v2 needs SSE4.2, SSSE3, POPCNT and CMPXCHG16B. Precompiled framework code targets x86-64-v3. A v2 CPU runs, but starts more slowly.
- A hypervisor can hide these flags. Check inside the guest: `grep -o -m1 -w -E 'sse4_2|avx2' /proc/cpuinfo`.
- Set the CPU model of the virtual machine to `host` or to x86-64-v2 or later before you upgrade.

### Port And URL Contract

- The image listens on 8080 by default. The manifest sets `ASPNETCORE_URLS` to `http://0.0.0.0:8080` explicitly. That variable replaces `ASPNETCORE_HTTP_PORTS`, so never set both.
- Never bind to `localhost` in a container. Nothing outside reaches it.
- The container port, the probe port and the `targetPort` of the Service must be the port that Kestrel uses.
- A gRPC host sets its two listeners in code, from `Server:GrpcPort` and `Server:ProbesPort`.

### Container Runtime Limits

The runtime reads the limits of the container at startup and sizes itself.

| Resource | Behavior | Rule |
|---|---|---|
| memory | The heap limit is 75% of the container limit. Above it, the process throws `OutOfMemoryException` before the kernel kills it. | Always set a limit. Without one, the heap is sized for the node. |
| garbage collector | Server GC with a heap that follows the live data (DATAS). With one processor, Workstation GC. | Keep it. A change needs an ADR with a measurement. |
| CPU | `Environment.ProcessorCount` follows the CPU limit, rounded up. The thread pool and the heaps follow it. | The manifest has no CPU limit, because a limit throttles and shows as slow responses, not as errors. The count is then the one of the node. On a large node, set `DOTNET_PROCESSOR_COUNT`. |

WARNING: `DOTNET_GCHeapHardLimit` and `DOTNET_GCHeapHardLimitPercent` read a hexadecimal number. Change them only after a measurement.

### Secrets And Config Injection

- Secrets and settings of an environment come from the manifest and the secret store at run time ([security.md](security.md#secrets)). The image is the same everywhere.
- Do not commit an `appsettings.<Environment>.json` for staging or production.
- The process validates its settings at startup ([configuration.md](../foundations/configuration.md)). A bad value stops the rollout, not a request.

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

- Set `HostOptions.ShutdownTimeout`. Its default is 30 seconds, which is the complete default grace of Kubernetes. The platform would kill the process in the middle of the drain.
- A worker has no drain delay, because nothing routes to it. Its budget is one attempt plus the settlement.
- Do not add a `preStop` sleep. It would repeat the drain delay.

### Windows Dev, Linux Containers

- Production runs Linux containers. The chiseled images have no Windows variant. Windows containers need an [ADR](../../platform/process/decision-records.md).
- The gate passes on three systems, but the container is the truth. Build and start the image before you blame it. Path case, line endings and open files differ ([cross-platform.md](../foundations/cross-platform.md)).

### Orchestration

- [docker-compose.yml](../templates/docker-compose.yml) is the local stack.
- [k8s-deployment.yaml](../templates/k8s-deployment.yaml) is the rollout. Size the resources from a load test.
- [k8s-migrate-job.yaml](../templates/k8s-migrate-job.yaml) is the migration of one release.

### Production Migrations

1. Create the Job with `kubectl create`. It gets a new name for each release.
2. Wait for it. Stop the rollout when it fails.
3. Apply the Deployment with the same digest.

- A normal start never migrates. Several replicas would do it at the same time.
- Use [two database users](../../platform/operations.md#data). The Job may change the schema, and the application may not. [roles.sql](../reference/exampleservice/db/roles.sql) creates the second one and gives it access to each new table. Run it once in each database, as the user of the migrations and before the first one. Without it, the first query after the rollout ends with "permission denied".
- Follow the [four releases](../../platform/operations.md#data) for a breaking change ([add-migration.md](../recipes/add-migration.md)).

## Common Mistakes And Forbidden Patterns

- A container that runs as root, or a shell in the runtime image.
- An image built again for another environment.
- A liveness probe that checks a dependency. A database outage then restarts every pod.
- No memory limit.
- A migration on a normal start.

## Verification And Proof

- `docker build` succeeds. The container starts, both probes answer, and each log line names the service and the version.
- `docker inspect` shows the user 1654, the exec-form entry point and the labels of the tag.
- Stop the database. `/readyz` fails and `/livez` does not.
- Send SIGTERM during a slow request. `/readyz` returns 503, a new request in the drain delay succeeds, and the slow request completes.
- `Environment.ProcessorCount` and the heap limit follow the limits of the container (`dotnet-counters`).
- The migration Job ends with 0 before the rollout starts.
