# Recipe: Add A Save Field

For state that must survive the exit, while old saves keep working. [save-and-load.md](../systems/save-and-load.md) has the rules.

## Files To Touch

- the schema class, such as [game_state.gd](../reference/examplegame/persistence/game_state.gd): the field, `VERSION`, writing, reading, migration
- a fixture of the old version, `test/fixtures/saves/save_v<N-1>.json`
- the tests of the save service

## Steps

1. Write a save of the **current** version, and commit it as the fixture: give each field a value in `tools/write_save_fixture.gd`, then run `godot --headless -s res://tools/write_save_fixture.gd`. Do this first. It is the only proof that real old saves still load. Never change it later.
2. Raise `VERSION` by one, [also for an optional field](../decisions/0002-every-save-field-bumps-the-version.md).
3. Add the field with a type and a default.
4. Change writing and reading in the same commit. A field that only one side knows is lost without an error. Encode a `Vector2` or a `Color` as separate fields.
5. Write `_migrate_v<N-1>_to_v<N>(data)`, which adds the default to old data. Append it to the chain. Never change a migration that shipped.
6. Check type and range on load. In a save, a bad value rejects the file, and the backup loads. In the settings, it falls back to the default.
7. If the game now refuses a file that it accepted before, treat that as a decision. Write an ADR if players lose saves.

## Invariants

- `VERSION` only increases. A number is never used again.
- There is one migration for each version, and load runs them in order.

## Proof

- Round trip: a value that is not the default survives save and load.
- The fixture loads. The new field has its default, and every other field is unchanged.
- A truncated file and a wrong type take the documented path. Nothing crashes.
- `./verify.sh` passes.
