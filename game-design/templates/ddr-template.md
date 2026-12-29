<!--
Copy to design/decisions/NNNN-kebab-title.md in the project. NNNN is the next number with four digits. Never reuse or renumber.
Use Proposed during review. Identify pre-prototype bets and the evidence that would reopen them.
Once accepted, change only the status. Record a replacement decision in a new DDR.
Rules: [design-decision-records.md](<HANDBOOK_URL>/decisions/design-decision-records.md). Delete this comment.
-->

# NNNN. Short Imperative Title

- **Status:** Proposed | Accepted | Rejected | Superseded by NNNN | Deprecated
- **Date** `<YYYY-MM-DD>` · **Owner** `<PROPOSER>`
- **Last updated** <DATE AT ACCEPTANCE> · **Sync trigger** <DECISION OR CHANGE REQUIRING A SUCCESSOR>
- **Pillar(s) affected:** <PILLAR NAME(S)>

## Context

<The problem of the player, the tension between pillars, the constraint (scope, platform, rating, team), and the assumptions behind this decision. State what is hard to reverse. Economy structures, control schemes and progression shapes harden when content is built on them. Give facts, no solution yet.>

## Decision

<The decision in one clear sentence. Then the detail that a reader needs to act: the affected workbook keys, the systems it touches, the content it requires. Write a settled choice ("Stamina regenerates only out of combat"), not a proposal.>

## Alternatives Considered

- **Option A** — <what it was, whether it was prototyped or only argued, and why it was rejected. "Rejected on discussion alone" is allowed but weaker. Say so.>
- **Option B** — <the same.>

## Consequences

### Good

- <The player experience that this makes possible, tied to the pillar it serves.>

### Bad

- <The accepted cost: content that becomes invalid, tuning debt, a player expectation. Name the observable signal that would reopen the decision: a playtest metric, a telemetry threshold, a review theme.>

### Neutral

- <What a future owner must know: new tuning values, and the documents and workbook rows that must follow this decision.>

## Playtest Evidence

<!-- Each entry names its source and its limits. -->

- **Session(s):** <LINKS TO PLAYTEST REPORTS>
- **What was tested:** <THE PROTOTYPE OR BUILD, the variants compared, the number of testers and their freshness (first-time or returning)>
- **What was observed:** <the finding that decides between the alternatives above, quoted or measured, not "players liked it">
- **Confidence and gaps** <LIMITS OF EVIDENCE>. For a pre-prototype bet, name the assumption, missing evidence and specific re-evaluation trigger. Leave the experience claim open until tested.

## Links

- **Supersedes:** <NNNN, and set the status of that DDR to `Superseded by` this one, or "None">
- Use the status field above for the forward link to any successor.
- **Related:** <DDRs, playtest reports, workbook rows, issues or pull requests>
