# Checklist: New Project

Use this after [spec intake](../../platform/process/spec-intake.md).

## Create

- [ ] Clone the handbook at the ref that the project will follow. See [point a project at this handbook](../../platform/README.md#point-a-project-at-this-handbook).
- [ ] Use the Node release that [.nvmrc](../templates/.nvmrc) pins.
- [ ] Run the generator. The directory must be empty or absent.

```bash
node typescript/templates/new-project.mjs service orders-api ../orders-api
```

For a service of a [suite](../../platform/suite.md), add `--suite` and write into `services/<name>`:

```bash
node typescript/templates/new-project.mjs service orders ../shop/services/orders --suite
```

The workflows then go to `.github/workflows/orders-*.yml` in the root. They run in the folder of the service, react to the tag `orders/v1.2.3`, and publish the image `<repository>/orders`. Copy the other `.github` files from the [templates](../templates/README.md) once into the root, and add each service to `dependabot.yml`.

| Shape | Result |
|---|---|
| `service` | the complete HTTP and PostgreSQL example with delivery files |
| `worker` | the complete event example with delivery files |
| `frontend` | the complete React example |
| `package` | a library or a CLI with one module and one test |

- [ ] Prove the unchanged project before you edit it.

```bash
cd ../orders-api
git init
npm ci                      # for the package shape: npm install
npm run verify
npm run test:integration    # service and worker
docker compose up --build --wait   # service
curl --fail localhost:8080/livez localhost:8080/readyz
docker compose down
```

## Make It Yours

- [ ] Replace the placeholders in the files that the generator listed. This command finds the rest, also in hidden folders:

```bash
rg --hidden --glob '!.git' --glob '!node_modules' '<[A-Z][A-Z0-9_]+>' .
```

- [ ] Build the first real feature beside the widget example, then delete the example: its routes, use case, repository, migrations, tests and roles.
- [ ] Delete the CI and release jobs that the shape does not use. The comments name them.
- [ ] Run `npx prettier --write .` after you edit Markdown.

## Decide

- [ ] The identity provider, issuer and audience are named.
- [ ] A worker has a real broker client with TLS in place of the in-memory one, and `DATABASE_URL`. Without it, the stores are in memory.
- [ ] A frontend has a backend-for-frontend, or an ADR that says why it needs none.
- [ ] Resource limits come from a load test.
- [ ] The runbook, SLO and dashboard links work.

## Proof

- [ ] A clean clone passes `npm ci` and `npm run verify`.
- [ ] The integration job is required in CI.
- [ ] The project has the parts of [adoption.md](../../platform/process/adoption.md#the-parts). The [verify skill](../../platform/process/agent-verification.md#the-verify-skill) is complete. Its driver passed from a clean checkout, and it failed when the code was broken on purpose.
- [ ] The container answers both probes, then exits 0 on SIGTERM inside 30 seconds.
- [ ] The process refuses to start with `AUTH_ENABLED=false` and no `APP_ENV`.
