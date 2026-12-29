# Platform Fixtures

One example of each shared shape. Treat these files as the contract.

| File | Shape | Defined in |
|---|---|---|
| `problem.json` | error body | [http-contract.md](../http-contract.md#errors) |
| `problem-validation.json` | error body with field failures | [http-contract.md](../http-contract.md#errors) |
| `page.json` | list response | [http-contract.md](../http-contract.md#lists) |
| `event.json` | event envelope | [events.md](../events.md#envelope) |
| `log-record.json` | the access record of one request | [operations.md](../operations.md#logs) |
| `access-token-claims.json` | access token payload | [security.md](../security.md#user-and-service-tokens) |

## Use In A Reference

1. Copy the files that the package needs into a directory named `platform-fixtures`.
2. Compare the member names and JSON types of real output with the fixture. The values differ.
3. For `page.json` and `event.json`, compare the envelope. The content of `items` and `data` belongs to the service.
4. For a consumer or client, parse the fixture with one extra unknown property. It must succeed.

`./verify` requires each copy to be identical to the file here.
