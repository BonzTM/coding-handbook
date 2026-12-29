# Architecture Decision Records

When a decision needs a record, and how to write it.

## Default Approach

Write a record when a decision is hard to reverse, or when a later reader would ask "why is it like this?". Examples: storage, broker, transport, tenancy, authentication, a second service, and every difference from a default of this handbook. An easy choice inside one package needs none.

1. Copy the [template](../templates/adr-template.md) to `decisions/NNNN-short-title.md` in the project. Use the next number.
2. Write the context, the decision, the cost and the alternatives. One page is enough.
3. Open it with the change that it explains. The merge accepts it.

- **Do not edit an accepted record.** To change the decision, write a new record, and set the status of the old one to `Superseded by NNNN`.
- State what would make you look at the decision again.
- When a person ordered the choice, for example a framework, write that. It is a valid reason.

The first record of a project lists the choices of the [spec intake](../checklists/spec-intake.md) that differ from the defaults. The defaults need no record.

## Common Mistakes And Forbidden Patterns

- A record without a rejected alternative or without a cost.
- A record weeks after the change.
- A decision in a chat or a wiki only.

## Verification And Proof

- Each difference from a handbook default has a record.
- The numbers have no gap and no duplicate.
- A new developer can explain the storage, the transport and the tenancy from `decisions/` alone.
