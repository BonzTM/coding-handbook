# Scoping And Production

Milestones, the policy on the vertical slice, and how to cut scope without cutting the identity of the game.

## Default Approach

- Scope is a budget, not a wish list. Each milestone has written entry and exit criteria before it starts. It exits on them, never on the calendar.
- Gate a milestone on a playable build, not on documents. A milestone that nobody can play cannot be evaluated.
- The scope statement of each milestone is one page, from the [one-page template](../templates/one-page-gdd.md).
- The [pillars](../foundations/design-pillars-and-vision.md) decide what to cut. Work that serves no pillar can be cut from the first day.
- A scope change to an invariant (a pillar, a verb of the core loop, the systems roster) needs a [DDR](../decisions/design-decision-records.md).

### Milestone Ladder

The names follow Ask a Game Dev, ["Game Dev Glossary: Prototype, Vertical Slice, First Playable, MVP, Demo"](https://www.tumblr.com/askagamedev/746300998961741824/game-dev-glossary-prototype-vertical-slice). Rami Ismail gives the rule for the two main questions: a prototype answers whether you should make the game, and the vertical slice answers whether you can (["Prototypes & Vertical Slice"](https://ltpf.ramiismail.com/prototypes-and-vertical-slice/)).

| Milestone | Question | Exit criterion | Quality |
|---|---|---|---|
| Prototype | Should we make this? | The core loop is fun in isolation, and a stated experience goal survived playtests. See [prototyping.md](../quality/prototyping.md) | throwaway, ugly on purpose |
| First playable | Does the loop hold up in context? | The [core loop](../foundations/core-loops.md) is playable from start to end with placeholder assets | placeholders everywhere |
| Vertical slice | Can we make this? | One small part of the game has all major systems together at the intended final quality | final quality, narrow scope |
| Production | Can we make this repeatedly? | The pipeline produces units that can ship, at a measured, sustainable rate, against a frozen systems roster | can ship |

- Prove the loop before starting a slice. If the project skips the slice, record the alternative and its exit criteria in a DDR under the policy below.
- Each milestone exit is a [design review](../checklists/design-review.md) of the build. If it depends on a playtest, [playtest readiness](../checklists/playtest-readiness.md) comes first.

### Vertical Slice Policy

- **Use it to reduce risk and to get funding.** It brings design, code, art, audio and QA together on one goal, and publishers judge it for funding. It typically takes 1 to 3 months ([Ask a Game Dev](https://askagamedev.tumblr.com/post/77406994278/game-development-glossary-the-vertical-slice)). It is not an automatic best practice.
- **Expect to rebuild it.** Slice content is often made again when the systems settle. Budget it as money spent to learn, not as shipped content. A plan that counts slice assets as production output needs a DDR.
- **Resist early polish.** Do not polish slice content before the loop has survived playtests.
- **Choose an alternative on the record.** The known ones are horizontal prototyping (broad and shallow across systems) and "fake" slices for a pitch. The DDR states the funding or the risk that it serves.
- **The slice sets the quality bar** for production. A slice with more polish than production can sustain is a lie about the schedule.

### Scope Cuts And The Cut List

- Keep a ranked cut list from the first milestone. This is a convention of this handbook. It holds each feature and content batch, ordered by their distance from the pillars. Under time pressure, cut from the top. Without the list, cuts land on whatever is unfinished.
- Cut [arcs before loops](../foundations/core-loops.md#loops-and-arcs). Cutting an arc makes the game smaller. Cutting a loop makes it a different game.
- Write a DDR when the cut removes a system or a loop, or when a pillar depends on it. If it touches a pillar, it is a change of the vision and also needs a pillar revision.
- Any other executed cut, such as a content batch, gets a dated line in the cut list, with the reason and the expected saving.
- With these records, the next owner knows what was removed on purpose and what was never built.
- After a cut, check the loop diagram, the [economy flows](../disciplines/economy-and-progression.md) and the [difficulty curve](../disciplines/difficulty-and-balance.md). A cut that leaves a loose faucet, sink or difficulty spike is only half done.

### Content And Systems Budget

- Classify each line item as loop or arc. An arc costs roughly per minute of play and is consumed once. A loop costs money up front and pays back in each session in which players master it.
- A system creates play only while it has [patterns to teach](../foundations/core-loops.md#fun-as-learning). Spend on depth in the loops that carry the game, not across many shallow ones.
- Freeze the systems roster at slice exit or the documented equivalent before production. Production adds content against frozen systems. A new system reopens integration, balance and tutorial work across everything already built, and therefore requires a DDR.
- Decide the number of systems early and the amount of content late. The targets for levels and content move with the cut list.

## Common Mistakes And Forbidden Patterns

- "It is May, so we are in production."
- A loop that is cut to save an arc because the arc was further along.
- A scope statement that is a feature list without exit criteria.

## Verification And Proof

- Each milestone had its entry and exit criteria before it started. The current build is checked against them, not against the date.
- A [playtest report](../templates/playtest-report.md) has the answer to "should we make this" from before any slice work was scheduled.
- The slice or its documented alternative meets the agreed exit criteria. For a playable slice, link the [session report](../templates/playtest-report.md) showing unaided traversal by a fresh tester.
- The cut list is ranked against the pillars. Each executed cut has a dated line there or, where the rule above asks for it, a DDR.
- The systems roster in production matches the approved pre-production roster, or DDRs cover the difference.
- The one-page scope statement of each milestone is current and matches the build that a reviewer can play.
