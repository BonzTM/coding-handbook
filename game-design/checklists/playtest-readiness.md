# Playtest Readiness Checklist

This gate decides whether a session is worth running. Dry-run the script, build and capture setup before confirming recruits. Complete participant checks before play. A fresh tester who meets a broken build or an unscripted session is spent forever ([Will Wright on first-time testers](https://www.masterclass.com/classes/will-wright-teaches-game-design-and-theory/chapters/playtesting)).

[playtesting.md](../quality/playtesting.md) owns the method. [run-a-playtest.md](../recipes/run-a-playtest.md) has the steps.

## Build

- [ ] The build survives a full scripted dry run on the test device. For a paper prototype, run the same check with the exact rules, materials and starting layout.
- [ ] The build or paper rules carry an exact version so every finding maps to the tested artifact.
- [ ] Known blockers on the tested path are fixed or fenced off. Everything else is stable or cut from the build, never half-working.
- [ ] Any debug overlays, cheats, placeholder text or facilitator notes that would contaminate first impressions are hidden.
- [ ] A way to recover during the session exists: a save, a restart point or a reset by the facilitator. One bug does not end the session.
- [ ] Before an external test, remapping, text size and subtitles still work. See [accessibility.md](../disciplines/accessibility.md#test-with-the-options-on).

## Script And Questions

- [ ] The design questions were written before the script. Each one traces to a pillar or an open decision.
- [ ] Each question says what counts as an answer, so that nobody can reinterpret the results to flatter the build.
- [ ] A session [script](../templates/playtest-script.md) exists (greeting, framing, tasks, prompts, debrief). Each tester gets the same session, and results are comparable.
- [ ] The script observes. It has no leading questions and explains nothing beyond the scripted framing.
- [ ] The script sets a stopping point for each task. The observer records interventions and flags assisted results.

## Recruiting

- [ ] Recruits match the question. First-time and onboarding questions get fresh testers who have never seen the game, and depth and balance questions get returning or experienced testers.
- [ ] The roster shows who has already seen the game. No earlier tester is booked for a first-time question.
- [ ] Nobody who built the feature tests it. Play by the team answers other questions.
- [ ] The number and length of sessions and a backup for no-shows were set before the invitations, so that the schedule does not cut the debrief.

## Capture And Consent

- [ ] Each question has a capture channel: observer notes, a recording or telemetry. [Telemetry](../operations/live-tuning-and-telemetry.md) covers these questions, not everything.
- [ ] A note-taker who is not the facilitator is assigned. One person cannot run the script and record behavior at once.
- [ ] Written consent for recording and data use is collected before the session. Minors have guardian consent.
- [ ] If the build is confidential, the NDA is a separate signature before exposure, not a part of the consent form.
- [ ] Recordings and notes have a named storage place, an access list and a deletion date. Raw footage never leaves the team.

## Proof

- [ ] Someone who did not write the script completed a full dry run of script, build and capture setup.
- [ ] Each question has at least one task and one capture channel. Cut a question without them, and cut a task that answers no question.
- [ ] The [report](../templates/playtest-report.md) has the build ID, questions and answer criteria before the first tester arrives.
