# Recipe: Add A Signal Contract

For a signal that crosses a scene boundary. [signals-and-decoupling.md](../foundations/signals-and-decoupling.md) has the rules.

## Files To Touch

- the script that emits, and each script that receives
- the owner that connects them, or the `.tscn` file for a connection inside one scene
- the event bus, only when no common ancestor can connect them
- tests

## Steps

1. Check that the signal reports something that has happened. If it should start something, write a method call.
2. Declare it with typed parameters and a `##` comment [directly above](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_documentation_comments.html). The comment says when it fires, what each parameter holds and, on a bus, which system emits it.

   ```gdscript
   ## Emitted after damage or healing is applied.
   signal health_changed(old_value: int, new_value: int)
   ```

3. Emit it after the state has changed, with values of the emitter.
4. Connect: in the editor inside one saved scene, otherwise in code where the owner creates the node.
5. For a bus signal, add only the declaration to the bus. One system emits it.
6. When you change an existing signal, change every connection and test in the same commit.

## Invariants

- A receiver gets values, not a reference into the emitter.
- A command as a name shows a wrong design, not a wrong name.

## Proof

- A test checks the emission and the values. It fails when you remove the `emit` and when a value is wrong.
- The Signals panel shows the connections, and none is broken.
- The change adds no `get_parent()`.
- `./verify.sh` passes.
