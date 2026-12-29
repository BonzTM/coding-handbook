# Onboarding And Handoff

> For people. An agent that changes code does not need it.

How a person takes over a project that follows this handbook. The outgoing owner uses [checklists/handoff.md](checklists/handoff.md).

## First Day

1. Read the `README.md` of the project. Run it with compose.
2. Run `make verify` and `make integration`.
3. Read `decisions/`. It says why the system is like this.
4. Follow one request through the code: route, handler, use case, query.
5. Read `docs/runbook.md`. Open each dashboard.
6. Make a small change, and take it to production.

## Questions That An Owner Can Answer

- Who uses the service, and what happens to them when it is down?
- How do you deploy, and how do you roll back?
- Where are the secrets, and how do you rotate each one?
- Which alert fires most often, and what do you do then?
- What data does it store about people, and how do you delete it?
- When was the last restore test?
- Which decision would you change, and what prevents it?

If the documents do not answer a question, ask the outgoing owner, and write the answer down.
