# Errors And Logging

How failures travel through the code, and how records leave the process.

## Default Approach

[The HTTP contract](../../platform/http-contract.md#errors) owns the error body and codes. [Platform operations](../../platform/operations.md#logs) owns the log fields.

### Exceptions

- `core/errors.py` defines an exception for each condition that a caller branches on. A service needs no base exception, because `problems.py` maps each class. A library has one, so that a caller can catch every failure of the library.
- An outcome that every caller must handle is a return value, for example `Order | None` from a repository. Do not use an exception for it.
- Catch only to map, retry within a bound, compensate or add context. Use `raise New from error`.
- Catch the narrowest type. `except Exception` belongs only in the recovery middleware, the worker loop and the readiness check.
- An adapter maps library failures to core exceptions once. For example, `db/engine.py` maps a lost connection to `DependencyUnavailableError`.
- Use a bare `raise` to pass on the same exception. Never compare exception text to decide.
- Let `asyncio.CancelledError` pass after cleanup.
- Use `except*` only where the owner can handle one part of an `ExceptionGroup`.

### HTTP Errors

`api/http/problems.py` maps core, validation and framework failures. `RecoveryMiddleware` handles everything else.

WARNING: Do not register `exception_handler(Exception)`. Starlette runs it outside user middleware, so the 500 loses its request ID, its headers and its access record.

### Logging

- `telemetry/logging.py` configures stdlib `logging` once with `dictConfig`. There is one JSON format and no text mode. Pipe to `jq` for reading.
- Use `logging.getLogger(__name__)`. Write fixed text and put scalars in `extra`.
- Give uvicorn `log_config=None` and `access_log=False`. Otherwise it installs its own plain-text handlers and logs query strings.
- Keep the `httpx2` logger at `WARNING`. At `INFO` it logs full URLs.
- The formatter adds the service, request and trace fields. Call sites do not repeat them.
- The formatter writes only scalar fields. It replaces an object with its type name, so no `repr` leaks. It cannot recognize personal data in a string. Review each `extra` field.
- Log an error once, where it is handled. Use `logger.exception` only inside a handler.
- Exception text can contain personal data. For [a database error](../../platform/operations.md#logs), the formatter writes only the SQLSTATE and the constraint name. For every other exception in the chain, it writes the first line without a query string, because Pydantic puts the input on the next lines.
- Set `hide_parameters=True` on the engine and `hide_input_in_errors=True` on every model and settings class. They also protect output that does not go through the formatter.
- Do not put a value from outside into the text of an exception.
- A library adds only `logging.NullHandler`.

## Common Mistakes And Forbidden Patterns

- A bare `except`, an empty handler, or a swallowed cancellation.
- The same failure logged in two layers.
- A value inside `message`, or an object in `extra`.
- A secret, a token, a body or personal data in a record. See [data handling](../../platform/process/data-handling.md).
- `print()` in a service.

## Verification And Proof

```bash
uv run pytest tests/unit/telemetry tests/unit/api/http
```

Compare a real access record with the platform fixture. Prove that an unhandled error writes one record and keeps its request ID.

Related: [observability](../operations/observability.md), [HTTP services](../services/http-services.md).
