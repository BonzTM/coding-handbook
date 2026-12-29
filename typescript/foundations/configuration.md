# Configuration

Typed startup configuration and feature-flag rules for predictable TypeScript processes.

## Default Approach

Read external configuration once, parse it with Zod, and inject one immutable typed object from composition.

### Sources And Precedence

Define precedence explicitly, normally command-line override where supported, process environment, local development file, then safe code default. Production secrets come from the deployment platform, not committed files.

Keep environment variable names uppercase and service-scoped where collision is possible. Commit `.env.example` with descriptions and safe placeholders. Never commit `.env` or production-like credentials.

### Parsing And Normalization

Treat `process.env` as `unknown` string input. Parse booleans, integers, durations, URLs, lists, and enums explicitly. Reject partial parses, empty required values, out-of-range numbers, unsafe destinations, and ambiguous booleans.

Apply defaults in the schema or one mapper. Report all invalid key names at startup when practical, but never print values for secret keys. Freeze or expose the parsed object as readonly.

Copy [config/index.ts](../reference/exampleservice/src/config/index.ts). It shows the pattern:

- Select only the names that the schema owns, then parse with `z.strictObject`. The platform injects other variables.
- Parse a number from digits. Never use `Number(value)` on its own, because an empty string becomes 0.
- Check combinations in `superRefine`: authentication outside development, and shutdown phases that fit the platform grace.
- Report the key and the rule for each error. Never print a value.

Shared names, such as `APP_ENV` and `HTTP_PORT`, come from the [operations contract](../../platform/operations.md#configuration-names). Do not read `NODE_ENV`. Libraries read it, so the image sets it to `production`.

### Ownership And Access

Only `src/config` and the OpenTelemetry SDK read the environment. Core modules never read `process.env`. Composition passes narrow configuration slices to the adapters that own them.

Configuration is startup state by default. A value that must change without restart needs an explicit dynamic-configuration design covering validation, atomic replacement, failure fallback, telemetry, and operator control.

### Secrets

Secrets have provenance, access policy, and rotation procedure. Prefer mounted files or runtime injection from the platform. Validate presence without logging values. Rolling restart is the default refresh mechanism unless live reload is an accepted requirement.

### Feature Flags

Feature flags are temporary operational controls, not permanent architecture.

- Every flag has an owner, purpose, default, creation date, expiry or removal condition, and removal issue.
- Use safe, deterministic defaults; absence must not accidentally enable risk.
- Evaluate at one owned boundary and pass the resulting decision inward.
- Define targeting inputs and privacy constraints; do not send sensitive attributes to a flag vendor without approval.
- Test enabled, disabled, missing-provider, and stale-configuration behavior.
- Emit low-cardinality evaluation or rollout telemetry; never put user IDs in metric attributes.
- Remove the losing branch, config, tests, and telemetry when rollout is complete.

Flags do not bypass authorization, validation, schema compatibility, or database migration safety. Kill switches fail toward the documented safe behavior when the provider is unavailable.

### Frontend Configuration

Vite-exposed variables are public and embedded at build time. Never place secrets in `VITE_*` values. Validate the public configuration before application render and distinguish build-time values from runtime-served configuration.

## Common Mistakes And Forbidden Patterns

- Reading `process.env` throughout the codebase or during module import.
- JavaScript truthiness used to parse boolean strings.
- Secret values in startup errors, logs, snapshots, source maps, or frontend bundles.
- Environment-specific behavior encoded as scattered `NODE_ENV` branches.
- Mutable configuration singleton changed by tests.
- A permanent feature flag with no owner or removal condition.
- A flag used to hide an incompatible database or message change.

## Verification And Proof

- Tests cover valid, missing, empty, malformed, defaulted, and out-of-range inputs.
- Startup fails before accepting work and identifies invalid key names safely.
- Search confirms only the configuration module reads environment state.
- `.env.example`, deployment values, runbook, and schema use the same names.
- Both feature-flag branches and provider-failure behavior are tested.
- A secret rotation exercise proves the documented restart or reload path.
- Frontend artifact inspection shows no server secret or unintended environment value.

Related: [project-setup.md](project-setup.md), [../operations/deployment.md](../operations/deployment.md), and [../operations/security.md](../operations/security.md).
