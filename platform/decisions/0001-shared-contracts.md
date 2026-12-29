# 0001. One owner for cross-language contracts

- Status: accepted
- Date: 2026-12-29

## Context

Four language handbooks each defined errors, JSON casing, token claims, event envelopes, log fields and ports. A review on 2026-12-29 compared them:

- Go required the token claim `tenant_id`. C# required `tenant`. One token could not serve both.
- Go used `snake_case` JSON and its own error body. C# and Python used `camelCase` and RFC 9457.
- The TypeScript worker rejected CloudEvents-shaped messages. The TypeScript frontend rejected any added response property.
- Each language wrote a different log schema.

No check compared one language with another.

## Decision

`platform/` owns every value that crosses a process boundary. Language handbooks own the implementation. References test their output against shared fixtures.

| Value | Choice | Reason |
|---|---|---|
| Errors | RFC 9457 plus `code`, `requestId`, `errors` | published standard; three of four handbooks used it |
| JSON | `camelCase` | two handbooks required it; native to browser clients |
| Events | CloudEvents 1.0 | published standard; Go and C# already used its names |
| Logs | `snake_case` with `trace_id` and `span_id` | names from the OpenTelemetry specification |
| Metrics | OpenTelemetry with OTLP | one pipeline for traces and metrics in all languages |
| Idempotency | one transaction with an advisory lock | a separate claim can stay in progress after a crash and block retries for 24 hours |
| Token claims | `sub`, `tenant_id`, `roles` | matches RFC 9068 style and Go |

## Alternatives

- **Keep four copies and add a comparison check.** Rejected. A check cannot compare prose, and each new language adds a copy.
- **Move all guidance to one place.** Rejected. Implementation rules differ by language and would raise the reading cost.
- **Prometheus scraping for metrics.** Workable. Rejected as the default because traces already need OTLP. A suite can choose scraping for all services in an ADR.

## Consequences

- Go changes its error body, JSON casing and metrics. C# changes its tenant claim, money and column names. Existing projects keep their published contracts until they plan a breaking change.
- An agent reads one more short document for boundary work.
