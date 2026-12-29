# Project Setup

Repository shape of a service, worker, library or React application.

## Default Approach

Start with one npm package, one deployable, ESM, the newest Node.js line with LTS status, and current stable TypeScript. The [checklist](../checklists/new-project.md) generates the repository. Two TypeScript packages are installed on purpose. See [ADR 0002](../decisions/0002-typescript-7-side-by-side.md).

### Runtime And Packages

- Set `"type": "module"`. Set `engines.node` to the LTS line, for example `"26.x"`. A Current line is not for production.
- Pin the exact release in `.nvmrc`. CI reads that file. The Dockerfile uses the same release.
- Commit one `package-lock.json`. CI and release builds use `npm ci`, and people review every lockfile change.
- Pin tools in `devDependencies` and run them through npm scripts, never from a global installation.
- Use no workspace, shared package or build orchestrator without an [ADR](../decisions/architecture-decision-records.md).
- Node.js can run TypeScript, but it only removes the types. It ignores `tsconfig.json` and checks nothing. Use this for development commands only. Production runs the output of `tsc`.

### Source Layout

```text
src/
  api/        # inbound transport adapters
  config/     # environment parsing
  core/       # domain rules and ports
  db/         # PostgreSQL adapter
  lib/        # adapters for outbound HTTP, tokens and lifecycle
  telemetry/  # logger and OpenTelemetry construction
  main.ts     # process: configuration, telemetry, signals
  index.ts    # composition and shutdown order
```

- React uses `src/app`, `src/components`, `src/features`, `src/routes` and `src/lib`.
- Tests are beside their subject, or in `src/integration`.
- Business rules never live in `index.ts`, a route, a component or a database adapter.

### Compiler

Copy [tsconfig.json](../templates/tsconfig.json) for a backend or [the frontend tsconfig](../reference/examplefrontend/tsconfig.json) for React.

- Both enable `strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `noImplicitOverride`, `verbatimModuleSyntax`, `isolatedModules`, `noFallthroughCasesInSwitch`, `skipLibCheck` and source maps.
- A backend uses `NodeNext` and builds with [tsconfig.build.json](../templates/tsconfig.build.json), which keeps tests out of `dist/`. A frontend uses bundler resolution, and Vite emits.
- Set `types` explicitly. The compiler does not include every `@types` package by default.

### Scripts And Artifacts

- Copy the scripts from [package.json.txt](../templates/package.json.txt). `npm run verify` is canonical. The Makefile only forwards to it.
- Run `npm ci` before the gate. Do not put it inside a script that runs from the installed tree.
- Ignore `dist/`, coverage, local environment files and editor state in Git.

## Common Mistakes And Forbidden Patterns

- CommonJS in a new package, or an import without an extension that fails after the build.
- A different Node.js, npm or TypeScript version in local, CI and container builds.
- `npm install` in CI.

## Verification And Proof

- In a clean checkout, `npm ci` and `npm run verify` pass on the pinned release.
- The backend starts from `dist/`. The production bundle of the frontend loads.
- `.nvmrc`, `engines`, the lockfile, CI and the Dockerfile agree.
- The tree and the artifact contain no secret and no local file.

Related: [module design](module-design.md), [configuration](configuration.md), [CI and release](../operations/ci-and-release.md), [Node.js releases](https://nodejs.org/en/about/previous-releases), and [Node.js TypeScript support](https://nodejs.org/docs/latest/api/typescript.html).
