## Proof

- Before you plan or change behavior, read `platform/process/change-spec.md` and `platform/process/agent-verification.md` of the [coding handbook](https://github.com/BonzTM/coding-handbook) from its `main` branch. A local checkout can be on another branch, so read the published text: `git -C ~/git/coding-handbook fetch -q origin && git -C ~/git/coding-handbook show origin/main:platform/process/change-spec.md`. Without a checkout, use `https://raw.githubusercontent.com/BonzTM/coding-handbook/main/<path>`.
- Each page ends with a reading key. CI rejects a pull request without the keys, the handbook commit and a complete proof section.
- A green gate proves the code, not the program. For a change of behavior, also run `scripts/verify-runtime.sh`. Then drive the change itself with the skill `.agents/skills/verify/SKILL.md`.
- A risky change gets an independent review with the skill `.agents/skills/review-change/SKILL.md`.
