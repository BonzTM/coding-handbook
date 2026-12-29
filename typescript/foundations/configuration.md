# Configuration

Typed startup configuration and feature flags.

## Default Approach

Read the environment once, parse it with Zod, and inject one immutable object.

### Sources

- Precedence: command-line flag, environment, local development file, default in the schema.
- Production secrets come from the deployment platform.
- Commit `.env.example` with descriptions and safe placeholders. Never commit `.env` or a real credential.
- Shared names, such as `APP_ENV` and `HTTP_PORT`, come from the [operations contract](../../platform/operations.md#configuration-names). Do not read `NODE_ENV`. Libraries read it, so the image sets it to `production`.

### Parse

Copy [config/index.ts](../reference/exampleservice/src/config/index.ts).

- Select only the names that the schema owns, then parse with `z.strictObject`. The platform injects other variables.
- Parse each boolean, number, duration, URL, list and enum explicitly, with bounds. An empty required value is an error.
- Parse a number from digits. `Number("")` is 0.
- Check combinations in `superRefine`: authentication and database TLS outside development, and shutdown phases that fit the platform grace.
- Report every invalid key and its rule at once. Never print a value.

### Ownership

- Only `src/config` and the OpenTelemetry SDK read the environment, and not on import. Composition passes narrow slices to the adapters.
- Configuration is fixed after the start. A value that must change without a restart needs a design for validation, atomic replacement, fallback, telemetry and operator control.

### Secrets

- Each secret has an owner, an access policy and a rotation procedure. See the [security contract](../../platform/security.md#secrets).
- Rotate with a rolling restart, unless live reload is an accepted requirement.

### Feature Flags

A flag is a temporary control. Record its owner, purpose, default, creation date, removal condition and removal issue.

- The default is the safe behavior. A missing flag or an unavailable provider never enables a risk.
- Evaluate it at one boundary and pass the decision on.
- Send no personal attribute to a flag vendor without approval.
- Emit the variant as a metric attribute, never the user.
- After the rollout, remove the losing branch, the key, its tests and its telemetry.
- A flag never bypasses authorization, validation, compatibility or migration safety.

### Frontend

`VITE_*` values are public and fixed at build time. Put no secret in them. Validate them before the first render. Serve a value that differs by environment from the backend.

## Common Mistakes And Forbidden Patterns

- `Boolean(process.env.X)`, because `"false"` is true.
- `NODE_ENV` branches across the code.
- A test that changes a configuration singleton.
- A flag that hides an incompatible schema or message.

## Verification And Proof

- Tests cover valid, missing, empty, malformed, default and out-of-range values.
- A bad value stops the start before any work, and the message names the key only.
- `.env.example`, the manifest, the runbook and the schema use the same names.
- Tests cover both branches of a flag, stale configuration and a provider failure.
- A rotation exercise proves the restart path.
- The frontend bundle contains no secret and no unexpected value.

Related: [deployment](../operations/deployment.md) and [security](../operations/security.md).
