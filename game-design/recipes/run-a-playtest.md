# Recipe: Run A Playtest

Use this when a prototype or build is ready to test against open design questions. [playtesting.md](../quality/playtesting.md) owns the method.

## Files To Touch

- the design questions, from the one-page GDD or an open DDR
- a session script from the [script template](../templates/playtest-script.md)
- the [readiness checklist](../checklists/playtest-readiness.md): the dry run before confirmation and participant checks before play
- a report from the [report template](../templates/playtest-report.md), filed with the design documents of the project

## Steps

1. Write the design questions. Test the build against the experience goals, not against "do they like it". Cancel a session without questions.
2. Fill the [script](../templates/playtest-script.md) before recruiting. Map each question to a task, success criteria, time limit and capture method. Prepare a report with the same session ID, questions and criteria.
3. Dry-run the build, script and capture setup with the facilitator and a separate observer. Resolve blockers before confirming recruits.
4. Recruit for the question. Use fresh testers for first impressions and experienced testers for mastery. Complete the [readiness checklist](../checklists/playtest-readiness.md), including written consent, before play. Postpone the session if any required check fails.
5. Deliver the scripted opening. Observe without coaching. At the limit, log an incomplete task. Record any assistance separately.
6. Capture during play, not from memory afterwards. Write notes with a timestamp and the question that each one supports. Add recordings or data from an instrumented build where they exist.
7. Debrief with the scripted questions after play ends. Ask what happened, not what they would change.
8. File the report. Keep observations apart from interpretation. Mark each question as answered, partially answered or open, with evidence. Take each design change through [design review](../checklists/design-review.md), and record a reversed decision in a [DDR](../decisions/design-decision-records.md).

If the question is which numbers to change, gather the evidence here. Then continue with [tune-a-difficulty-curve.md](tune-a-difficulty-curve.md) or [balance-an-economy.md](balance-an-economy.md).

## Invariants To Preserve

- The dry run passes before confirming recruits and the full checklist passes before play.
- Fresh (Kleenex) testers are used exactly once, and only for first-time questions.
- Each finding cites a note with a timestamp, a recording or a metric, not the memory of the facilitator.
- One session gives one filed report. A session without a report did not happen.

## Proof

- script and report share a unique session ID, questions and criteria. The report records any assistance.
- each question in the report has a verdict and its evidence
- each note has a timestamp and belongs to a tester and a part of the session
- design changes from the report appear in design review or as DDRs, not as silent edits
