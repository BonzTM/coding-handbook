<!--
Copy to design/playtests/<YYYY-MM-DD>-<focus>-<session>-report.md. Delete the comments when the report is filled.
Write one report for each session, within a day.
Method: [playtesting.md](<HANDBOOK_URL>/quality/playtesting.md). Steps: [run-a-playtest.md](<HANDBOOK_URL>/recipes/run-a-playtest.md).
-->

# Playtest Report: <FOCUS> — YYYY-MM-DD

- **Session ID** <SAME ID AS SCRIPT>
- **Owner** `<COORDINATOR>` · **Last updated** `<DATE>` · **Sync trigger** <SESSION CLOSE OR CORRECTION>

- **Build:** `<commit / tag / build id>`
- **Script** <LINK TO THIS SESSION’S FILLED SCRIPT>
- **Facilitator / observers:** <NAMES>
- **Experience goals under test:** <GOALS> <!-- Copy them verbatim from the one-page GDD. A session tests against goals, never "see if they like it". -->

## Session Summary

<!-- Three to five sentences: what was tested, what happened, the main finding.
     Then one verdict line for each goal: met / partially met / not met, with the finding IDs that justify it. -->

- Goal 1: <VERDICT> (F<N>, F<N>)
- Goal 2: <VERDICT> (F<N>)

## Questions And Verdicts

| Script question | Criteria set before play | Outcome and assistance | Answered / partial / open | Evidence and next step |
|---|---|---|---|---|
| <ID AND QUESTION> | <OBSERVED BEHAVIOR REQUIRED> | <UNAIDED / ASSISTED / INCOMPLETE> | <VERDICT> | <EVIDENCE IDS OR GAP AND FOLLOW-UP> |

## Participants

<!-- IDs only, no names. A tester who has seen the game can never be a first-time tester again.
     Exclude repeat testers from first-exposure findings. Report their feedback separately. -->

| ID | Profile (target audience fit) | First-time tester? | Prior sessions | Notes |
|----|-------------------------------|--------------------|----------------|-------|
| P1 | <PROFILE> | yes/no | 0 | |

## Findings By Severity

<!-- One block for each finding, in this order:
     Blocker     — stops the test or invalidates a pillar. Fix it before the next session.
     Major       — a missed goal across participants.
     Minor       — friction despite success.
     Observation — a signal that needs more evidence.
     A finding records what participants did, not what they or you think should change.
     Every finding needs an evidence ID. Move unsupported hypotheses to follow-up questions. -->

### F1: <SHORT FINDING TITLE>

- **Severity:** Blocker | Major | Minor | Observation
- **Observed:** <OBSERVED ACTION, LOCATION AND TIMESTAMP, WITHOUT IDENTIFYING DETAILS>
- **Participants affected:** <n> of <N> (P1, P3)
- **Evidence:** E1, E2
- **Interpretation** <SUSPECTED CAUSE, ALTERNATIVE AND HOW TO DISTINGUISH THEM>
- **Decision** <CHANGE / INVESTIGATE / ACCEPT, OWNER AND ROUTED DOC>
- **Goal or pillar hit:** <which experience goal or design pillar this threatens>

## Evidence

<!-- Verbatim quotes, recording timestamps, observer notes and telemetry counts. Do not paraphrase a quote into your
     conclusion. A metric needs an observed behavior or a quote before it supports a finding. -->

| ID | Type (quote / timestamp / observer note / metric) | Redacted content or restricted reference | Participant ID |
|----|---------------------------------------------------|-----------------|-------------|
| E1 | <TYPE, TASK AND TIMESTAMP> | <OBSERVATION WITHOUT PERSONAL DETAILS> | P1 |

## Recommended Changes

<!-- These are proposals, not decisions. A change of a pillar, a loop or a system contract needs a DDR in design/decisions/.
     A change of numbers goes through the balance workbook. Each change names its findings. -->

| Change | Addresses | Route (DDR / tuning sheet / direct fix) | Owner |
|--------|-----------|-----------------------------------------|-------|
| <CHANGE> | F1 | <ROUTE> | <NAME> |

## Follow-Up Tests

<!-- What the next session must test again, and with whom. A change to onboarding, first-session clarity or the tutorial
     needs fresh testers, because everyone in this session is spent for that purpose. The next session also passes the
     [readiness checklist](<HANDBOOK_URL>/checklists/playtest-readiness.md). -->

- Re-test <FINDING/CHANGE> with <fresh | returning> testers; reuse script section <SECTION>.
- <NEXT>
