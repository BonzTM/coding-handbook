# Accessibility

The minimum that each project ships, and how to adopt more. Design it from the concept on. Never patch it in after content lock.

## Default Approach

- The working reference is the [Game Accessibility Guidelines](https://gameaccessibilityguidelines.com), a checklist that the industry maintains together. It ranks guidelines by reach, impact and cost, and groups them by impairment: motor, cognitive, visual, hearing, speech, general.
- The approach is [AbleGamers APX](https://ablegamers.org/apx/): patterns from research with which players modify the experience to their needs, applied during design ([GDC talk](https://gdcvault.com/play/1025719/Accessible-Player-Experiences-A-New)).
- Accommodations are available at every difficulty. [difficulty-and-balance.md](difficulty-and-balance.md#difficulty-curve) owns the challenge.
- [accessibility.md](../../godot/systems/accessibility.md) of the Godot handbook implements the minimum. [ratings-and-compliance.md](ratings-and-compliance.md) has the flash limit and the store tags.

### Minimum Bar

The [guidelines](https://gameaccessibilityguidelines.com/basic/) name the four most common complaints. Each project ships all four, whatever its genre or platform.

| Item | Requirement |
|---|---|
| Input remapping | The player can bind each gameplay action to any available input. Partial remapping does not count. Build the input layer for this from the first playable, because a hard-coded scheme is expensive to undo |
| Text size | UI and subtitle text scales up, and each screen works at the largest setting. The UI system renders the text. It is never baked into an image |
| Colorblind-safe signals | Color alone never carries information that gameplay needs. Each color signal has a second channel: shape, icon, pattern, position or label ([full list](https://gameaccessibilityguidelines.com/full-list/)). A recolor filter does not replace it |
| Subtitles | All speech and all audio with a meaning has subtitles, with a readable size and contrast against the scene |

To drop one of the four, write a [DDR](../decisions/design-decision-records.md) that states what is dropped and which constraint forces it. "We ran out of time" is a scheduling failure, not a reason.

### Tiers Above The Minimum

- **Basic:** adopt by default. These guidelines cost little and reach many players. List each one that you skip by name, with a reason, in the adoption sheet.
- **Intermediate:** decide for each project. Review the list at [concept intake](../checklists/concept-intake.md) and commit the selected set as scope, with its cost.
- **Advanced:** choose what serves the pillars and the audience. Track it as backlog with an owner.
- Keep the adoption sheet in the design documents. It marks each guideline as adopted, deferred with a reason, or not applicable with a reason. Each design review reads it.
- For Xbox platforms, also use the [Xbox Accessibility Guidelines](https://docs.xbox.com/build/game-principles/accessibility/xbox-accessibility-guidelines).

### Decide At Design Time

- The design note of each new mechanic states which senses and inputs it demands, what the second channel is, and what the player can modify. If the only feedback is a color flash or a sound, redesign the mechanic before it ships.
- Ask at concept intake. Remappable input and scalable UI are almost free when you build them in, and structural rework when you add them later.
- Let players modify the experience: separate volume channels, effects that can be turned off, and timing windows that can be adjusted where the design allows it. Offer settings for screen shake, flashes and other intense effects.
- Options follow the rules of [ux-and-onboarding.md](ux-and-onboarding.md). An accommodation that the player cannot find before the first challenge has failed.

### Test With The Options On

- Play full sessions with each minimum item: fully remapped, at maximum text size, with subtitles on and audio muted, and with color-critical scenes under colorblind simulation. The proof is a session, not a screenshot of the menu.
- At each milestone, do one run with muted audio and one in grayscale or colorblind simulation. These cheap internal runs find regressions. They do not certify the experience.
- Recruit players with disabilities for normal [playtests](../quality/playtesting.md). If a player cannot complete a task with an accommodation on, that is a defect, not feedback to triage away.
- Repeat the checks of remapping, text size and subtitles before each external test, because a UI rework can break them silently.

## Common Mistakes And Forbidden Patterns

- Relying on easy mode alone. The [basic guidelines](https://gameaccessibilityguidelines.com/offer-a-wide-choice-of-difficulty-levels/) say “Offer a wide choice of difficulty levels”. Check remapping, text, signals and subtitles across those settings.
- A few preset layouts, or "rebind everything except these actions", in place of remapping.
- Subtitles that leave out non-speech audio that carries meaning.

## Verification And Proof

- In a build, each action rebinds, each screen works at maximum text size, subtitles cover all speech and audio with a meaning, and no critical signal fails under colorblind simulation.
- The adoption sheet is current. Each basic guideline is adopted or has a reason, and the intermediate ones match the committed scope.
- Each dropped minimum item has a DDR.
- For each milestone, a muted session and a grayscale or simulation session were completed without a loss of information that gameplay needs.
- Playtest reports include full sessions with each minimum accommodation on, and sessions with disabled players.
