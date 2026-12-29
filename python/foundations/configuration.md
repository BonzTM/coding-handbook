# Configuration

Typed settings that stop the start when they are wrong.

## Default Approach

[Platform operations](../../platform/operations.md#configuration-names) owns the names and the production defaults. `src/<app>/config.py` owns one `pydantic_settings.BaseSettings` class. `main()` loads it once and passes values explicitly.

### Shape

- Use bounded numbers, typed URLs and literals. Put the unit in the name: `request_timeout_seconds`.
- Use `SecretStr` for a secret. Reveal it only where the client is built.
- Group settings in a nested model when they belong to one component and the flat list is hard to read. Set one `env_nested_delimiter` and document it.
- Check rules between fields in a validator, for example "authentication off needs a development environment" and "the database URL needs `sslmode=verify-full` outside development".
- Give a migration its own small class. `DatabaseSettings` needs only `DATABASE_URL`, so the Job needs no other secret.

### Sources

- The platform gives a setting as an environment variable, or a secret as a mounted file. For files, set [`secrets_dir`](https://docs.pydantic.dev/latest/concepts/pydantic_settings/#secrets) in `SettingsConfigDict`. A file has the name of the field. The environment wins when both exist. The reference uses the environment only.
- The code never reads a `.env` file. `make run` passes one with `uv run --env-file`, and Git ignores it. Tests therefore cannot pick up local values, and `OTEL_*` variables reach the SDK.
- Tests construct `Settings(...)` directly.
- Another source, such as a remote store, needs an ADR that states the precedence and what happens when it is unavailable.

### Failure

Catch `ValidationError` in `main()` and print every failed key with its reason, but no value. Pydantic's own text contains the input values, which include secrets. See `describe_errors()` in [the reference](../reference/exampleservice/src/exampleservice/config.py).

### Feature Flags

A flag is a typed setting with an owner, a safe default and a removal date. Change it with a deploy. Delete the flag and the unused branch after the rollout. A flag service is worth its cost only for targeting, a percentage rollout or a switch that cannot wait for a restart. It needs an ADR and a typed accessor with a last-known-safe value.

## Common Mistakes And Forbidden Patterns

- `os.environ` in any other module.
- A default for a required secret, or a fallback after a malformed value.
- A setting that is missing from `.env.example`, the README table or the manifest.
- A flag with no removal date.

## Verification And Proof

```bash
uv run pytest tests/unit/test_config.py
```

Test each missing key, a bad value, the rules between fields, and that no message contains a secret.

Related: [add config key](../recipes/add-config-key.md).
