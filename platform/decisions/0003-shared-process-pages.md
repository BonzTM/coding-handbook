# 0003. One copy of each process page

- Status: accepted
- Date: 2026-12-29

## Context

The Go, C#, Python, TypeScript and Rust handbooks each held the same nine process pages: spec intake, data handling, operability, incident response, onboarding, the handoff checklist, git workflow, decision records and rollout readiness. The 45 files had 41,700 words. The Go, C# and Rust copies were almost identical. The others had drifted, so the same question had several answers:

| Question | Different answers |
|---|---|
| Broker when the specification is silent | NATS JetStream, NATS or RabbitMQ, ask |
| Start value for the availability objective | 99.9%, no value |
| Default retention of personal data | until the user deletes it, until the purpose ends, shortest legal need |
| Merge method | squash, choice of the repository |
| Meaning of the ADR status `deprecated` | capability removed, still valid but discouraged |

Nothing in these pages depends on the language, except a few commands and library names.

## Decision

`platform/process/` holds one copy of each process page. Onboarding and the handoff checklist become one page. A language difference is one table row or one line that links to the language handbook. The language handbooks delete their copies and link here. The templates for ADRs and runbooks stay in each language.

[git-workflow.md](../process/git-workflow.md) requires a second reviewer only when a second maintainer exists. GitHub does not let authors approve their own pull request, so the old rule blocks every merge of a solo maintainer.

## Alternatives

- **Keep the copies and compare them in a check.** Rejected. A check cannot compare prose, and each new language adds nine pages.
- **Generate the copies from one source.** Rejected. An agent that works in two languages still reads the same text twice, and a reader cannot see which copy to edit.
- **Keep the pages in one language and link to it from the others.** Rejected. A Python project would depend on the Go handbook.
- **Put them in a new top-level folder.** Workable. Rejected because `platform/` already owns what all languages share, and the root `AGENTS.md` already routes to it.

## Consequences

- A project gets the same process in every language. A new language handbook writes none of these pages.
- A process change is one edit. It affects every language at once, so it needs an ADR when it changes a default.
- A language agent follows a link out of its handbook for these tasks.
- Links to the old pages break when a language deletes its copy. Its owner fixes the links, including the templates, in the same change. A project that pins an older handbook ref keeps the old pages.
