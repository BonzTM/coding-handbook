<!--
Copy to design/playtests/<YYYY-MM-DD>-<FOCUS>-<SESSION>-script.md. Fill it before recruiting.
Each moderated playtest runs from a filled copy. The report has the same date, focus and session ID.
Replace each <PLACEHOLDER>. Delete a section that does not apply, and say why.
Protocol: [playtesting.md](<HANDBOOK_URL>/quality/playtesting.md). Steps: [run-a-playtest.md](<HANDBOOK_URL>/recipes/run-a-playtest.md).
Dry run and pre-session checks: [playtest-readiness.md](<HANDBOOK_URL>/checklists/playtest-readiness.md).
-->

# Playtest Script: <FOCUS> — <YYYY-MM-DD>

- **Session ID** <UNIQUE NON-IDENTIFYING ID>
- **Owner** `<COORDINATOR>` · **Last updated** `<DATE>` · **Sync trigger** <SESSION OR BUILD CHANGE>

Purpose: test <WHICH SYSTEM, LEVEL, OR LOOP> against <WHICH EXPERIENCE GOAL OR DESIGN QUESTION>.

## Session Goals

A session without a question that it can refute is a demo, not a test.

- **Build under test:** <BUILD ID / COMMIT / VERSION> on <PLATFORM>.
- **Experience goal being tested:** <THE GOAL FROM YOUR PILLARS DOCUMENT, e.g. "players feel tension when X">.
- **Design questions (max 3):**
  1. <QUESTION, e.g. "Do players discover the dash without prompting by encounter 2?"> <FRESH REQUIRED: yes/no>
  2. <QUESTION> <FRESH REQUIRED: yes/no>
  3. <QUESTION> <FRESH REQUIRED: yes/no>
- **Success/failure criteria per question:** <WHAT OBSERVED BEHAVIOR CONFIRMS OR REFUTES EACH. DECIDE NOW, NOT AFTER>.
- **Tester profile:** <TARGET-AUDIENCE FIT; PRIOR GENRE EXPERIENCE REQUIRED OR EXCLUDED>.
- **Fresh-tester requirement:** questions about onboarding and first-time comprehension need testers who have never seen the game.

## Setup

- **Roles** — facilitator <NAME> and separate observer <NAME>.
- **Location / remote tooling:** <ROOM OR SCREEN-SHARE + RECORDING TOOL>.
- **Recording** <SCREEN / FACE CAM / NONE>. Confirm written consent for data use and any recording before play. Check guardian consent for minors. Keep forms outside the report.
- **Capture plan** <RESTRICTED LOCATION, ACCESS LIST AND DELETION DATE>
- **Build state:** installed and smoke-tested on the test machine <WHEN>; save/checkpoint prepared at <STARTING STATE>; debug overlays and cheats <DISABLED / ENABLED FOR: REASON>.
- **Telemetry:** <EVENTS THIS SESSION SHOULD CAPTURE, IF INSTRUMENTED>. It records what testers do. The session observes why.
- **Session length:** <MINUTES> play + <MINUTES> debrief. Hard stop at <TIME>.
- **Facilitator opening statement (read verbatim):** "<WE ARE TESTING THE GAME, NOT YOU. NOTHING YOU DO IS WRONG. PLEASE THINK ALOUD AS YOU PLAY. GETTING STUCK HELPS US LEARN. YOU CAN STOP AT ANY TIME.>"

## Warm-Up

Two minutes, maximum. It shows the baseline of the tester and gets them talking. It must not teach the game.

- **Background questions (before play):**
  - <"WHAT GAMES HAVE YOU PLAYED RECENTLY?">
  - <"HAVE YOU PLAYED ANYTHING IN THIS GENRE? WHICH?">
  - <QUESTION THAT CHECKS THE TESTER PROFILE ASSUMPTION ABOVE>
- **Think-aloud practice:** <ONE TRIVIAL NON-GAME TASK, e.g. "talk me through unlocking your phone">.
- **What the facilitator may say about the game before play:** <THE EXACT FRAMING IN ONE OR TWO SENTENCES, THE SAME FOR EACH TESTER>. Nothing more. If a tester needs more to start, that is a finding.

## Tasks And Prompts

Start with free play, to see what testers do unprompted. Then give directed tasks. Write each prompt verbatim. Improvised prompts leak hints and make sessions incomparable.

### Task 1: Free Play

- **Prompt (verbatim):** "<PLAY HOWEVER YOU LIKE. THINK ALOUD.>"
- **Duration:** <MINUTES>.
- **Watching for:** <WHICH DESIGN QUESTION THIS FEEDS; EXPECTED VS INTERESTING BEHAVIOR>.
- **Stopping rule** — stop after <N> minutes stuck. Log the task as incomplete. Record any assistance and its wording.

### Task 2: <DIRECTED TASK NAME — e.g. Reach The End Of Level 2>

- **Prompt (verbatim):** "<...>"
- **Start state:** <SAVE / CHECKPOINT>.
- **Success looks like:** <OBSERVABLE COMPLETION>.
- **Abandon after:** <TIME OR FAILURE COUNT>. This is data, not a failure of the session.
- **Watching for:** <WHICH DESIGN QUESTION THIS FEEDS>.

### Task 3: <TASK NAME>

- **Prompt (verbatim):** "<...>"
- <SAME FIELDS AS ABOVE>

<!-- One block for each task. Cut a task that feeds no question of the session. -->

- **Mid-play probes (only these, only when the tester pauses):** "<WHAT ARE YOU TRYING TO DO?>", "<WHAT DO YOU EXPECT THAT TO DO?>", "<WHAT ARE YOU LOOKING AT?>". Never ask "do you like it?" during play. Never explain a mechanic that the game should teach.

## Observation Notes

Observers record behavior, not opinions.

| Timestamp | Task | Observed behavior (verbatim quote or action) | Maps to question # | Assistance or stop reason |
|---|---|---|---|---|
| <MM:SS> | <TASK> | <WHAT HAPPENED, NOT WHAT IT MEANS> | <1/2/3> | <...> |

- **Always log:** deaths/failures and where; hesitations longer than <SECONDS>; every facilitator intervention and its wording; misreads of UI, feedback or the game state during effects; when the tester stops thinking aloud.
- **Do not log interpretations during the session.** The diagnosis belongs in the report.

## Debrief Questions

Ask after play ends, open questions first. Answers are self-report. In a conflict they weigh less than observed behavior. Record them anyway.

1. "<DESCRIBE WHAT YOU JUST PLAYED TO A FRIEND IN A SENTENCE OR TWO.>" (comprehension check against the experience goal)
2. "<WHAT WAS THE BEST MOMENT? WALK ME BACK TO IT.>"
3. "<WHAT WAS THE MOST FRUSTRATING OR CONFUSING MOMENT?>"
4. "<WHAT DID <MECHANIC/UI ELEMENT UNDER TEST> DO? HOW DID YOU FIGURE THAT OUT?>"
5. "<WHAT WOULD YOU DO NEXT IF YOU KEPT PLAYING?>" (retention signal)
6. <QUESTION FOR AN UNRESOLVED SESSION GOAL. WRITE ONE FOR EACH OPEN QUESTION>
7. "<ANYTHING YOU EXPECTED THE GAME TO LET YOU DO THAT IT DIDN'T?>"

- **Never ask:** leading questions ("did you notice the tutorial hint?") or questions about the solution ("should the dash be faster?"). Testers report experience. The team designs the fix.
- **Close:** thank the tester, log compensation <AMOUNT/FORM>, and record that they are no longer a fresh tester.
