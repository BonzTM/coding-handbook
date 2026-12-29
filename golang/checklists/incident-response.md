# Incident Response Checklist

> For people on call. An agent that changes code does not need it.

Restore the service first. Find the cause later. Follow the [runbook](../templates/runbook.md) of the service.

## Assess

- [ ] Take the alert, and open a channel or a document. Write each action with its UTC time.
- [ ] Say in one sentence who is affected and how. Choose the severity. If you are not sure, choose the higher one.
- [ ] One person leads. For a severe incident, another one writes the updates.

## Restore

Take the first action that fits:

- [ ] A release or a setting changed shortly before: roll it back.
- [ ] The load is too high: scale within the limits of the runbook, or reject load.
- [ ] A dependency is down: use the documented fallback, and call its owner.
- [ ] Otherwise, compare a good and a bad instance: version, settings, logs, traces.

Change one thing at a time. Do not run a down migration, and do not delete data, without a second person.

## Inform

- [ ] Tell users what does not work, and when the next update comes. Send that update, also without news.

## End

- [ ] The objective is good again for 30 minutes.
- [ ] The data is correct. Send dead letters again. Repair partial writes.
- [ ] Temporary changes are reverted or have an issue.

## Learn

- [ ] Write the review within five working days: timeline, impact, causes, what helped. Do not blame a person.
- [ ] Each action has an owner and a date. Prefer a test or an alert over a rule for people.
- [ ] The runbook has what you missed during the incident.
