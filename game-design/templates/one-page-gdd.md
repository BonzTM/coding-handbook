<!--
Copy to design/<name>-one-pager.md, one file for each game concept or system.
Fill each <PLACEHOLDER>. Delete the comments before you share the page.
The result is one page. If a section is too long, cut detail or link to another document, but never add a second page.
Rules: [design-documentation.md](<HANDBOOK_URL>/foundations/design-documentation.md).
Steps: [write-a-one-page-gdd.md](<HANDBOOK_URL>/recipes/write-a-one-page-gdd.md).
-->

# <Game Or System Name> — One-Page Design

<One sentence: what this is (game concept | system inside <game>) and its current status (concept | prototyping | in production). Owner: <name>. Last updated: <date>. Sync trigger: <change that requires a review>.>

<!-- Game concept only: if single-player/multiplayer or premium/live-service was defaulted, say so
here in bold. The requester must see it first. -->

## Hook

<One or two concrete sentences for a player: what they do, and why it is worth their next hour. No genre labels, no feature lists. A reader can retell it after one read.>

## Pillars

<!-- Use three to five pillars on the game overview. On a system page, name the pillars it serves.
A pillar is a filter, not a feature. It can kill a proposed feature. Rules:
[design-pillars-and-vision.md](<HANDBOOK_URL>/foundations/design-pillars-and-vision.md). -->

1. **<Pillar name>** — <one sentence: the experience it protects and what it excludes.>
2. **<Pillar name>** — <one sentence.>
3. **<Pillar name>** — <one sentence.>

## Core Loop Diagram

<!-- At intake, write the hypothesized loop in one sentence. Draw the diagram when loop design starts.
Show the player actions, with the reward of one step feeding the next. A photo of a whiteboard is acceptable.
The diagram must be correct. Rules: [core-loops.md](<HANDBOOK_URL>/foundations/core-loops.md). -->

```text
<ACTION 1: verb phrase>  -->  <ACTION 2: verb phrase>  -->  <ACTION 3: verb phrase>
        ^                                                          |
        +---------------- <REWARD / RESOURCE that re-motivates ACTION 1> ----------+
```

- **Loop frequency**: <seconds for each moment-to-moment cycle; minutes for each session cycle.>
- **What the player is mastering**: <the skill or pattern that the loop teaches. A loop with nothing left to learn goes stale.>

## Player Experience

- **Target player**: <who, described by motivation (for example Quantic Foundry dimensions), not demographics.>
- **Experience goals** — <TWO TO FOUR FOR THE GAME, RELEVANT SUBSET FOR A SYSTEM. NAME THE BEHAVIOR THAT WOULD SUPPORT OR REFUTE EACH.>
- **Aesthetics, dynamics, mechanics**: <two or three MDA terms in order of priority; the behavior that should produce them; the rules that create or change it.>
- **Session shape**: <expected session length and where a session naturally ends.>
- **Reference points**: <two to four existing games and the one element borrowed from each, or "unknown". No "X meets Y" without the element.>

## Scope And Risks

<!-- A one-pager without a named riskiest assumption is not done. -->

- **Riskiest assumption**: <the claim that, if false, kills the concept.>
- **Next proof**: <prototype | first playable | vertical slice> — <what it must demonstrate, by <date>.>
- **Team and budget**: <people x time available for the next proof.>
- **Out of scope**: <two or three tempting features that this page excludes.>
- **Decisions** — <LINKS TO RELEVANT DDRs AND WORKBOOK KEYS>
- **Open questions** — <UNRESOLVED QUESTION AND NEXT TEST>
- **Open risks**: <ordered list, worst first; each with the mechanism that retires it (prototype, paper test, spike).>

## Assumptions

<!-- Each answer that came from the defaults of the concept intake, not from the requester. -->

| Assumption | Default taken | Who can change it |
|---|---|---|
| <PLATFORM, AUDIENCE, AGE, REGIONS, ...> | <VALUE> | <NAME> |

## Success Criteria

<!-- A playtest observation, a telemetry read or a build milestone can check each criterion. "Players have fun" is
not a criterion. "First-time testers replay the loop unprompted" is. -->

- [ ] <Criterion for the experience goal, verified by a playtest.>
- [ ] <Criterion for the core loop, for example "fresh testers complete N loop cycles without prompting".>
- [ ] <Criterion for scope, for example "next proof ships by <date> within the stated team and budget".>
- [ ] <Kill criterion: the observable result that means stop, as concrete as the lines above.>
