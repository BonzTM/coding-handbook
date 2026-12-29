# Decisions

How to record a decision, the default choices, and the records behind them.

## Contents

| Document | Use |
|---|---|
| [architecture-decision-records.md](architecture-decision-records.md) | when a decision needs a record, and its format |
| [framework-selection.md](framework-selection.md) | default packages, and the bar for a new one |
| [0001-python-versions.md](0001-python-versions.md) | interpreter for services, floor for libraries |
| [0002-httpx2.md](0002-httpx2.md) | outbound HTTP client |
| [0003-one-process-standard-loop.md](0003-one-process-standard-loop.md) | uvicorn process model and event loop |
| [0004-router-builders.md](0004-router-builders.md) | how a route gets its use case |

Shared decisions for all languages are in [platform decisions](../../platform/decisions/README.md). A project keeps its own records in its own `decisions/` directory. Copy [the ADR template](../templates/adr-template.md).
