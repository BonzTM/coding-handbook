# Recipe: Add Config Key

Use this for a new setting, limit, endpoint, flag or secret.

## Files To Touch

- `src/<app>/config.py`
- `.env.example`, the README table and `k8s/deployment.yaml`
- `tests/unit/test_config.py`

## Steps

1. Look for the name in [the shared configuration names](../../platform/operations.md#configuration-names). Use it if it exists.
2. Add a typed field with bounds. Put the unit in the name. Use `SecretStr` and no default for a secret.
3. Make the production value the default, or require the key.
4. Pass the value to its owner through a constructor.
5. Add the key to every operator surface in the same change.

## Invariants To Preserve

- Only `config.py` reads the environment.
- A missing or invalid value stops the start and names the key, never the value.
- A feature flag has an owner and a removal date.

## Proof

```bash
uv run pytest tests/unit/test_config.py
make verify
```
