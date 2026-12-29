# Application Suite

How several services, workers and frontends form one product.

## Default Approach

### Repository

Use one repository for a suite that one team owns and releases.

```text
contracts/
  http/<service>/openapi.yaml   or openapi.json when a framework generates it
  events/<type>.schema.json
  proto/<domain>/v1/*.proto
services/<name>/        one complete project per service, in any language
frontends/<name>/
deploy/                 manifests for each environment
e2e/                    tests that cross service boundaries
compose.yaml            the whole suite for local development
AGENTS.md               routes to each service and to this handbook
```

- Each directory under `services/` is a complete project from its language handbook, with its own lockfile and gate. "Repository root" in a language handbook means this directory.
- A repository with one service keeps its contracts in `api/`, with the same content as `contracts/`.
- Services share contracts, not code. Do not import one service from another.
- Use separate repositories when teams, access rules or release cycles differ. Then publish `contracts/` as a versioned package.

### Split A Service Only For A Reason

Start with one deployable. Split when a part needs its own scaling, failure isolation, data ownership, access rules or release cycle. Record the reason in an ADR.

### Data Ownership

- One service owns each table. Other services use its API or events.
- Do not share a database user between services.
- Do not use a distributed transaction. Use an outbox and a compensating action.

### Contracts

- The provider owns its contract file. A consumer generates its client or types from that file.
- CI compares each contract with the main branch and fails on an unreviewed breaking change.
- Commit generated code. CI regenerates it and fails on a difference. If the normal build of a language always generates it, as `build.rs` does in Rust, do not commit it.

### Calls Between Services

- Use events when the caller does not need the answer. Use HTTP or gRPC when it does.
- HTTP is the default. Use gRPC for internal calls that need streaming or a strict schema. Browsers do not call gRPC services directly.
- Follow [service-to-service authentication](security.md#service-to-service) and the [deadlines](operations.md#deadlines). Pass the remaining deadline to the next service.

### Edge

- One gateway or ingress terminates TLS, applies coarse rate limits and routes to services. It holds no business rules.
- A browser application talks to one backend-for-frontend on its own origin. See [browsers](security.md#browsers).
- Services still authenticate each request behind the gateway.

### Local Development

- `docker compose up --wait` starts the suite with databases, broker, identity provider and collector.
- Every long-running service has a healthcheck. Each migration job has a dependant with `condition: service_completed_successfully`. Without one, `--wait` fails when the job exits.
- Inside the network, every service listens on its standard port. On the host, assign ports in one table in the root README: 8080, 8081, 8082 for services, 5432 for PostgreSQL, 8090 for the identity provider.
- A developer can run one service from source against the rest in containers.
- Local authentication uses the [local identity provider](local-identity/README.md) with its test users. It does not use the authentication switch.

### Tests Across Services

| Level | Proves | Runs |
|---|---|---|
| unit and integration, per service | behavior of one service | every change to that service |
| contract | provider output and consumer parser match `contracts/` | every change to a contract or its users |
| end-to-end | the few journeys that earn money or protect data | before each deploy, against the built images |

Keep end-to-end tests few. A failure that a contract test can find belongs in a contract test.

### CI And Release

- Select jobs by path. A change in `contracts/` runs every user of that contract.
- One required status job summarizes the selected jobs.
- Release each service on its own version. Tag it `<service>/v<semver>`. Change the tag filter of the release workflow from `v*` to `<service>/v*`, and run its steps and the image build in `services/<service>`. An image tag cannot contain a slash, so use only the part after the last slash. Put the service into the image name, `<registry>/<owner>/<repository>/<service>`, or two services with the same version overwrite each other's tag.

### Deploy Order

1. Expand the database schema.
2. Deploy consumers that accept the new shape.
3. Deploy producers and servers that emit it.
4. Deploy clients that use it.
5. Contract the schema after no version reads the old shape.

Every step must be safe to stop at and safe to roll back.

## Common Mistakes And Forbidden Patterns

- A shared library that holds domain types for several services.
- Two services that write the same table.
- A synchronous chain of three or more services in one user request.
- An end-to-end suite in place of contract tests.
- Services that must deploy at the same time.

## Verification And Proof

- A new clone starts the suite with one command.
- Stop one service. Confirm that the others degrade as documented and recover without a restart.
- One trace covers a request that crosses HTTP and an event.
- Roll back one service by one version. Confirm that the suite still works.
