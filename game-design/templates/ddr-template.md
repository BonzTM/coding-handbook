<!--
DDR template (MADR-style, adapted for design decisions). Copy to the PROJECT repo as design/decisions/NNNN-kebab-title.md.
NNNN is the next zero-padded, monotonically increasing number. Never reuse or renumber.
Once accepted, change only the status. Record a replacement decision in a new DDR.
Use Proposed during review. Identify pre-prototype bets and the evidence that would reopen them.
Process: ../decisions/design-decision-records.md
-->

# NNNN. Short Imperative Title

- **Status:** Proposed | Accepted | Superseded by NNNN | Deprecated
- **Date** `<YYYY-MM-DD>` · **Owner** `<PROPOSER>`
- **Last updated** <DATE AT ACCEPTANCE> · **Sync trigger** <DECISION OR CHANGE REQUIRING A SUCCESSOR>
- **Pillar(s) affected:** <PILLAR NAME(S)> — see the project's pillar doc, per [design-pillars-and-vision.md](<HANDBOOK_URL>/foundations/design-pillars-and-vision.md)

## Context

The design forces in play: the player problem, the pillar tension, the constraint (scope, platform, rating, team), and the assumptions that make this decision necessary and non-obvious. State what is hard to reverse — economy structures, control schemes, and progression shapes calcify once content is built on them. Keep it factual — no solution yet.

## Decision

The decision, stated in one clear sentence, then any detail needed to act on it: the affected workbook keys, the systems it touches, the content it obligates. Write it as a settled choice ("Stamina regenerates only out of combat"), not a proposal.

## Alternatives Considered

- **Option A** — what it was, whether it was prototyped or only argued, and why it was rejected.
- **Option B** — same. "Rejected on discussion alone" is a legal but weaker entry; say so explicitly.

## Consequences

What becomes true once this is in effect.

### Good

- Positive player-experience outcome enabled by this decision, tied to the pillar it serves.

### Bad

- Cost accepted: content invalidated, tuning debt, player expectation set. Name the observable signal that would trigger re-evaluation (a playtest metric, a telemetry threshold, a review theme).

### Neutral

- Follow-on facts a future owner must know: knobs now exposed, docs and balance sheets that must track this value.

## Playtest Evidence

The evidence this decision rests on. Every entry names its source and its limits — telemetry says what players did, playtests say why (see [operations/live-tuning-and-telemetry.md](<HANDBOOK_URL>/operations/live-tuning-and-telemetry.md)).

- **Session(s):** link the playtest report(s) — [playtest-report.md](playtest-report.md) instances in the project repo, run per [quality/playtesting.md](<HANDBOOK_URL>/quality/playtesting.md).
- **What was tested:** the prototype or build, the variant(s) compared, tester count and freshness (first-time testers or returning).
- **What was observed:** the finding that discriminates between the alternatives above, quoted or measured — not a general "players liked it".
- **Confidence and gaps** <LIMITS OF EVIDENCE>. For a pre-prototype bet, name the assumption, missing evidence and specific re-evaluation trigger. Leave the experience claim open until tested.

## Links

- **Supersedes:** NNNN (and flip that DDR's status to `Superseded by` this one), or "None".
- Use the status field above for the forward link to any successor.
- Related DDRs, playtest reports, balance sheets, issues, or PRs.
- Handbook references: record process in
  [design-decision-records.md](<HANDBOOK_URL>/decisions/design-decision-records.md);
  framework vocabulary this record uses in
  [frameworks-and-models.md](<HANDBOOK_URL>/decisions/frameworks-and-models.md);
  handoff context in [onboarding-and-handoff.md](<HANDBOOK_URL>/onboarding-and-handoff.md).
