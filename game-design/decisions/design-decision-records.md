# Design Decision Records

An architecture record (ADR) says how the system is built. A design decision record (DDR) says what the game is and why. [decision-records.md](../../platform/process/decision-records.md) owns the common process: status, numbers, content, and how a new record replaces an old one. This page adds what is specific to design.

## Default Approach

### When

Write the DDR before the change lands and before the design review signs it off. These decisions always need one:

| Area | Decision |
|---|---|
| [Pillars](../foundations/design-pillars-and-vision.md) | a pillar added, removed or weighted differently, or a feature that violates one. Each later decision depends on it |
| [Core loop](../foundations/core-loops.md) | a change at any frequency: moment, session or meta |
| [Framework or model](frameworks-and-models.md) | a step past the default: DDE in place of MDA, another motivation model, another economy notation |
| [Economy structure](../disciplines/economy-and-progression.md) | a currency added or removed, faucets and sinks connected differently, a different monetization model |
| [Difficulty](../disciplines/difficulty-and-balance.md#dynamic-difficulty-policy) | hidden dynamic adjustment, which is forbidden by default |
| [Accessibility](../disciplines/accessibility.md#minimum-bar) | a dropped item of the minimum bar. A skipped basic guideline goes into the adoption sheet instead |
| [Scope](../operations/scoping-and-production.md) | a cut that removes a system or a loop, or that a pillar depends on. A skipped slice. A new system in production |
| [Audience](../foundations/player-psychology.md#motivation-profiles) | a new audience, platform or genre that makes the motivation profile for recruiting invalid |
| Defaults | each deviation from a default of this handbook. The default of the handbook stays for everyone else |

Skip the DDR for a tuning value, such as a drop rate, a damage number or a timer. The [workbook](../templates/balance-spreadsheet-spec.md) and the playtest reports are its record. Records for numbers that are easy to undo hide the important ones.

### Evidence

- Name the evidence that forced the decision: a playtest report, a prototype outcome or a telemetry finding. An answer to a lens is a hypothesis, never proof.
- If evidence could not exist yet, say that this is a bet from before the prototype. A reviewed pre-prototype bet can bind a project decision while the player experience remains unproven. Record the missing evidence and the trigger for review.

### Files

Store DDRs in the project under `design/decisions/`, from the [DDR template](../templates/ddr-template.md):

```text
design/decisions/0001-pillars-and-framework-baseline.md
design/decisions/0002-single-soft-currency.md
design/decisions/0003-cut-coop-mode.md
```

- The first record is the baseline: the pillar set, the target experience and the framework choices. Later deviations are then visible.
- ADRs for code stay in `decisions/`. A decision that affects both, such as an engine that limits the design or a pivot that forces a rebuild, gets one record on each side. The records link to each other.
- Link `design/decisions/` from the one-page GDD and the project README.

## Common Mistakes And Forbidden Patterns

- Taste as the reason, when evidence was obtainable.
- A DDR that hides scope creep. It records a decision. It does not exempt a feature from the pillars.

## Verification And Proof

- `ls design/decisions/` shows a record for each decision in the table, including the baseline `0001`.
- Numbers are unique and increase monotonically. Gaps are valid. After acceptance, only the status may change.
- Each DDR names its evidence, or declares the bet and the trigger for review.
- The one-page GDD and the README link the directory. The [design review](../checklists/design-review.md) confirms that open DDRs are resolved before build commitment.
- A new design owner can answer each "why is the game this way?" from the records, without asking a person.
