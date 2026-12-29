# Handoff Checklist

For the transfer of a project to a new owner. [onboarding-and-handoff.md](../onboarding-and-handoff.md) has the reading path and the questions.

## Knowledge

- [ ] `README.md`, `AGENTS.md`, the runbook and `decisions/` describe the system of today.
- [ ] Each open decision and each known problem is an issue.
- [ ] Things that only the old owner knew are written down.

## Access

- [ ] The new owner can deploy, read the telemetry and reach the database through the approved path.
- [ ] The new owner is in `CODEOWNERS`, in the on-call plan and in the alert routes.
- [ ] Each secret has a location and a rotation procedure. The secrets that the old owner knew are rotated.
- [ ] The access of the old owner ends on a date.

## Verification

The new owner does these alone:

- [ ] `make verify` and `make integration` in a new clone.
- [ ] A deployment and a rollback in a test environment.
- [ ] One alert, from the page to the runbook step that ends it.
- [ ] A restore of a backup into a test database.
