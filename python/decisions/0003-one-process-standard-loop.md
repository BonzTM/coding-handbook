# 0003. Run one uvicorn process on the standard event loop

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The template installed `uvicorn[standard]`, which adds `uvloop`, `httptools`, `watchfiles`, `websockets`, `python-dotenv` and `PyYAML`. The deployment page permitted several `--workers` in some cases.

A service keeps its admission limit, drain state, signing keys and connection pool in the process.

## Decision

- A container runs one uvicorn process. The platform adds replicas. `--workers` is not used.
- The template installs plain `uvicorn`. The service uses the event loop of the standard library and the `h11` parser.

## Consequences

### Good

- One limit is one limit. A probe describes the only process, and shutdown has one owner.
- An interpreter upgrade waits for two compiled packages less. The image has fewer packages to patch.

### Bad

- A service that spends much time in the loop or the parser can be slower. We did not measure this. Run a load test before you decide.
- A large host without an orchestrator needs several containers.

## Alternatives Considered

- **Several workers.** Rejected: each one multiplies the limits and the pool, and a probe reaches only one of them.
- **Keep `uvloop` and `httptools`.** Both have wheels for the current interpreter. Add them when a load test of the service shows a gain, and record the result.
