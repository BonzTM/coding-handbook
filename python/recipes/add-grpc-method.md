# Recipe: Add gRPC Method

Use this when a gRPC service gets or changes one method. [gRPC services](../services/grpc-services.md) has the layout and settings.

## Files To Touch

- `api/proto/<domain>/v<N>/<domain>.proto`
- `src/<app>/generated/`, only through `make proto`
- `src/<app>/api/grpc/<resource>.py`
- the use case in `core/`, and tests

## Steps

1. Add the method and messages. Give new fields new numbers. Reserve the name and number of a removed field.
2. Run `make proto`. Review the complete diff.
3. Write the servicer method: parse, call one use case, map the result.
4. Add each new core exception to the status table.
5. Confirm that the use case checks the role.

## Invariants To Preserve

- Generated types stay out of `core`.
- An existing field keeps its number, type and meaning.
- Status messages are stable codes, not exception text.
- Metric attributes are the method and the status only.

## Proof

```bash
make proto && git diff --exit-code src
uv run pytest tests/unit/api/grpc
make verify
```

Test through a loopback channel: success, invalid input, another tenant, no token, a missing role and a deadline.
