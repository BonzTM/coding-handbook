# Design Handoff Checklist

Transfer of the design ownership of a game, for people: the new owner, the outgoing owner and a producer who confirms it. A change to one design does not need this page. [handoff.md](../../platform/process/handoff.md) owns the general transfer (build, access, secrets, open items). This page adds the design.

## Read In This Order

Read these in the project, not in the handbook.

| Step | Read | Learn |
|---|---|---|
| 1 | one-page GDD | what the game is, who it is for, the target experience |
| 2 | pillars | the three to five pillars, and at least one thing that was cut because of them |
| 3 | core loop diagram | the actions at each frequency (moment, session, and meta if there is one), and which loop is the game |
| 4 | DDRs. First the newest and the proposed ones | why the main choices were made, what was rejected, what is open |
| 5 | balance workbook | where each value lives and how it is derived, not only its number |
| 6 | the last three playtest reports | what players did against what the design intended, and what changed |
| 7 | the current build | the design as it exists. Play the full core loop before you change anything |

Step 7 is the gate. Documents describe the intent. The build is the ground truth, and the two drift. If you cannot run the build and play its loop from start to end, the handoff is not done.

## Questions For The New Owner

- [ ] What are the pillars? Which recent feature was cut or reshaped because it failed one?
- [ ] What is the core loop at each frequency, and which mechanic does it teach players to master?
- [ ] Which parts of the game are loops and which are arcs, and does the production budget reflect that split?
- [ ] Where does each tuning value live? Can I trace any one of them to its cost curve or economy model?
- [ ] What are the faucets and sinks? Which flow is watched now for inflation or starvation?
- [ ] Which options are dominant or dead now, and what is the plan to tune them?
- [ ] When was the last playtest, what did it find, and what changed because of it?
- [ ] Where do fresh testers come from, and how is that pool protected?
- [ ] Which dashboard answers which design question? Which live values ship through remote config, and which through a client build?
- [ ] Why are the main design choices the way they are?
- [ ] Which decisions are open or proposed, and which evidence is missing?
- [ ] What is in scope for this milestone, and what was cut? What must the next milestone prove?

## Transfer

- [ ] The outgoing owner explained the pillars and one real cut that they caused.
- [ ] The balance workbook has all derivations. Restore each derivation that is missing before you leave.
- [ ] If the project uses [scenario records](../templates/scenario.md), the incoming owner reproduced one case and compared the result with the recorded expectation.
- [ ] Each open DDR was discussed. Each undocumented decision became a [DDR](../decisions/design-decision-records.md).
- [ ] The playtest operation was handed over: past reports, the script in use, the source of fresh testers and any scheduled sessions.
- [ ] For live projects, ownership of telemetry dashboards, remote-config values and running A/B tests is transferred. The new owner can read and change them independently.
- [ ] The one-page GDD, the loop diagram and the workbook describe the game of today, not the pitch.
- [ ] The new owner knows who approves scope changes, who owns the milestone gates, and who decides when design and production conflict.

## Proof

- [ ] The new owner ran a playtest without help, with [run-a-playtest.md](../recipes/run-a-playtest.md) and the [readiness checklist](playtest-readiness.md).
- [ ] The new owner answered the questions above without help. Each missing answer is now written in the project.
