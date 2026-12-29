# Glossary

Terms with a special meaning here. The linked page has the rule.

| Term | Meaning |
|---|---|
| attempt | one try to handle an event, counted in the inbox row before the work ([events](services/eventing-and-messaging.md)) |
| chiseled image | the runtime image without shell and package manager ([deployment](operations/deployment.md#runtime-image)) |
| Core | the project with the behavior, without HTTP, EF Core and the broker ([design](foundations/solution-and-project-design.md)) |
| dead letter | a stored message that needs an operator |
| drain delay | the time in which `/readyz` fails and the listener still accepts ([shutdown](foundations/cancellation-and-async.md#graceful-shutdown-and-draining)) |
| fake | a small working implementation of a port for tests ([testing](quality/testing.md#test-doubles)) |
| fallback policy | the authorization rule for every endpoint without its own one ([security](operations/security.md#authorization)) |
| gate | `pwsh ./verify.ps1`: restore, format, build, test, audit |
| golden file | a committed expected output that a test compares ([testing](quality/testing.md#golden-files)) |
| inbox | the table that shows which events a consumer already applied |
| outage | the store or the broker does not answer. It costs no message an attempt. |
| outbox | the table of events that wait for publishing, written with the change |
| port | an interface in Core, named for what Core needs |
| problem kind | one published error code with its status and text ([errors](services/http-services.md#error-responses)) |
| relay | the one process part that publishes the outbox |
| settlement | the acknowledgement or the return of a message, after its result is stored |
| shape | the kind of project: `http`, `grpc`, `worker`, `library` |
| surface | a set of types that is published together, with one JSON context ([JSON](foundations/serialization.md)) |
