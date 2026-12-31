# New Project Checklist

From an empty directory to a service that passes its gate and starts in a container.

## Create It

- [ ] Finish [spec-intake.md](../../platform/process/spec-intake.md). Choose the shape: `http`, `grpc`, `worker` or `library`. Several services form a [suite](../../platform/suite.md).
- [ ] Install PowerShell 7, Docker, and the SDK that [global.json](../templates/global.json) names.
- [ ] Choose the handbook revision: a tag or a commit SHA ([why](../../platform/README.md#point-a-project-at-this-handbook)).
- [ ] Run the command. It ends with `verify: OK`:

  ```powershell
  pwsh <handbook>/csharp/templates/new-project.ps1 -Shape http -Name Shop -Repository acme/shop -Ref <revision> -Destination ~/git/shop
  ```

- [ ] Replace the placeholders that the command lists. Add a `LICENSE` file.
- [ ] Start the container and ask both probes:

  ```bash
  docker compose up --build --detach
  curl -f --retry 30 --retry-delay 1 --retry-all-errors localhost:8080/livez localhost:8080/readyz
  ```

  The `grpc` shape has no database and no compose file:

  ```bash
  docker build --tag shop .
  docker run --detach --rm --name shop --env ASPNETCORE_ENVIRONMENT=Development --publish 8080:8080 --publish 9090:9090 shop
  ```

- [ ] Commit the result as the first commit, before any change of behavior.

## Make It Yours

- [ ] Replace the sample resource with the first real one ([add-http-endpoint.md](../recipes/add-http-endpoint.md), [add-grpc-method.md](../recipes/add-grpc-method.md) or [add-event-consumer.md](../recipes/add-event-consumer.md)). Create a new first migration while no environment has the old one.
- [ ] Delete what the specification does not need. Keep the gate, the error format, the security defaults and the telemetry.
- [ ] Set the issuer, the audience, the roles and the database user of each environment.
- [ ] Write the service level objectives and the owners into the [runbook](../templates/runbook.md).
- [ ] Record each decision that differs from the handbook as an ADR.

## Connect It

- [ ] CI is green on all three systems. Protect `main` and require the CI jobs.
- [ ] A test tag publishes an image, and `gh attestation verify` accepts its digest.
- [ ] The migration Job and the Deployment run in a test environment. A SIGTERM during a slow request loses nothing.
- [ ] Logs, metrics and traces arrive at the collector.

## Verification

```powershell
pwsh ./verify.ps1 -Integration
```

- [ ] The project has the parts of [adoption.md](../../platform/process/adoption.md#the-parts). The [verify skill](../../platform/process/agent-verification.md#the-verify-skill) is complete. Its driver passed from a clean checkout, and it failed when the code was broken on purpose.
