# Handoff

Transfer of a project to a new owner. You do not need this page for a single change.

The outgoing owner runs the transfer and goes through this page with the new owner. A missing document, access right or proof is a defect of the transfer. Track it. Do not waive it.

## Default Approach

### Read In This Order

Read these in the project repository, not in the handbook.

| Step | Read or run | Learn |
|---|---|---|
| 1 | `README.md` | purpose, shape, owner, entry points, configuration, how to run it |
| 2 | `AGENTS.md` | invariants, change routing, the gate |
| 3 | manifest, runtime pin and lockfile | supported versions, dependencies, tools |
| 4 | `decisions/`. First the newest records, the proposed ones, and the accepted ones that are not implemented yet | why the main choices were made, what is still open |
| 5 | source layout | which module owns what, forbidden dependencies, where resources start and stop |
| 6 | the gate and the integration suite, from a clean clone | the environment is reproducible. If this fails, stop: the transfer is not possible yet |
| 7 | `docs/runbook.md` | deploy, rollback, objectives, alerts, escalation |

### Questions For The New Owner

Answer each question without help. "I must ask the previous owner" is an open item. Write a missing answer into the project, not into a message.

| Topic | Questions |
|---|---|
| Build | How do I run it locally? How do I run one test? What does each stage of the gate prove, and what needs containers? How do I update the lockfile and the runtime? |
| Release | What starts a deployment? Which tag, commit, digest and provenance identify the running release? How do I do a dry run and a rollback? For a library, how is it built, versioned and published? |
| Architecture | Where is the composition root? Who owns each background task, how does it stop, and where are timeouts, retries and concurrency limits set? Which contracts have consumers outside the project, and which flags and deprecations are open? |
| Configuration | Where do values come from, which are required, and which reach the browser? Do the documented keys match the keys that the service reads? Where is each secret, who grants access, and how do I rotate or revoke it? |
| Data | Which migration is current, and who applies it? Which class, tenant, retention, deletion, redaction, audit and restore rules apply? |
| Dependencies | Which external systems does it call, and what happens when one is down? Which hosts can it reach? For messages, what are the rules for order, repetition and dead letters? |
| Operation | Who uses the service, and what happens to them when it is down? What are the objectives, and who owns the error budget? What does each alert mean, and what is the first action? Which dependencies affect `/readyz`? What are the known failures and capacity limits? When was the last restore test? |
| Decisions | Why were the database, broker, framework and deployment model chosen, and what would change that? Which handbook defaults does the project not follow? Who handles dependency updates and advisories? |

### Transfer

| Item | Do this |
|---|---|
| Documents | make the README, `AGENTS.md`, ADRs, changelog, configuration examples, schemas and runbook match the system of today |
| Review | put the new owner into `CODEOWNERS`, the review rules and the notifications |
| Access | grant the repository, CI, registry, package index, cloud, deployment, database, broker, secret store, telemetry and audit store. The new owner signs in to each one |
| Old access | revoke it on an agreed date, after the new access works. Confirm that no personal token of the outgoing owner remains in CI, a registry or a tool |
| Secrets | list the place, scope, consumer, owner, rotation steps, and last and next rotation of each secret. Never copy a value into a document. Rotate each secret that the outgoing owner knew |
| On-call | add the new owner to the rotation, remove the outgoing owner, and test the escalation path with its backup contact |
| Signals | move the ownership of objectives, dashboards, alert routes, status page and incident channels |
| Maintenance | move the ownership of dependency updates, advisories, the runtime pin, releases and publishing |
| Private reports | explain the paths for vulnerabilities, security incidents, privacy requests and audit questions |
| Knowledge | turn each unwritten decision into an ADR, each unwritten procedure into a runbook entry, and the rest into issues |
| Open items | give an owner and a date to each proposed ADR, incident, vulnerability, risk, flag, deprecation, migration, unstable test, dependency exception and workaround |

## Verification And Proof

The new owner does each of these from a clean clone, while the outgoing owner only watches:

1. Pass the gate and the integration suite.
2. Build and start the release artifact. For a library, install the built package in an empty project.
3. Do a dry run of a deployment, its migration and a rollback.
4. Receive a test alert and resolve it with the runbook.
5. Rotate one secret without exposing it.
6. Restore a backup into a test database.
7. Answer the questions above.

Then both owners record the open risks, the links to this evidence and the time when ownership changes.
