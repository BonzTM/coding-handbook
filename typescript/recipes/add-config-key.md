# Recipe: Add Config Key

Use this when a service or a frontend needs one more setting. Rules: [configuration](../foundations/configuration.md).

WARNING: Never put a server secret in `VITE_*`. The browser receives it.

## Files To Touch

- `src/config/index.ts` and its test; `src/index.ts`, or the adapter that receives the value
- `.env.example`, the manifests and the secret references
- README, changelog and runbook when an operator sees it

## Steps

1. Look for a shared name in the [operations contract](../../platform/operations.md#configuration-names). Otherwise choose the name, owner, source, safe default, sensitivity, unit and bounds.
2. Add it to the schema and to the list of owned names. Parse the string explicitly.
3. Pass only this value to the code that needs it.
4. Add a safe placeholder and a description to `.env.example`.
5. Update each environment and each secret grant before the rollout.
6. Document how a change takes effect: a restart, a rotation or a refresh.

```bash
npm test -- src/config
npm run verify
```

## Invariants To Preserve

- `.env.example`, the manifest, the schema and the runbook use the same name.
- An error names the key, never the value.

## Proof

- Tests cover valid, absent, empty, malformed, default and boundary values.
- An invalid value stops the start. The logs and the bundle do not contain the value.
- `npm run verify` is green.
