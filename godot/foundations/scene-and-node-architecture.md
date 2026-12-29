# Scene And Node Architecture

A game is a tree of self-contained scenes. Dependencies go down: the parent passes them in. Information goes up through signals.

## Default Approach

### Self-Contained Scenes

- Design each scene to ["have no dependencies"](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html). A scene that works only in one parent is coupled to it.
- A scene never reaches outside its root: no `get_parent()`, no `owner`, no `get_node("..")`, no absolute path such as `/root/...`, and no assumption about a sibling. The only exception is plumbing that the engine requires, for example a `Control` that asks its container. Give the reason at the call.
- A scene that needs something from outside declares it, as an exported property, a signal or a method. The parent supplies it. The parent knows the child, and the child does not know the parent.
- Other scenes use only its signals, methods and exported properties. They never use its internal node paths, because the layout can change.

### Pass In Dependencies

The [official guide](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) names five ways. Prefer them in this order.

| Way | Use it when |
|---|---|
| connect a signal | the parent reacts to the child. Signals are "extremely safe, but should be used only to 'respond' to behavior, not start it" |
| call a method | the parent starts behavior in the child |
| set a `Callable` property | the child calls behavior that the parent supplies |
| pass a node or object | the child works with an object of the parent over time |
| pass a `NodePath` | the child must resolve a node that the parent finds. This breaks silently when the tree changes |

Set exported properties before `add_child()`, or call an explicit `setup()` method. The child never searches for what it needs.

### Tree Shape

```text
Main        entry point: coordinates, holds no game rules
├── World   gameplay: replace its children to change the level
└── GUI     HUD, menus, overlays
```

- Choose parent and child by dependency, not by position on the screen. Ask: "Are the nodes dependent on their parent's existence?" If a node must outlive its parent or serve other scenes, move it under a neutral owner and pass a reference.
- [game-flow.md](../systems/game-flow.md) owns transitions, pause and quitting.

### Scene Or Script

- Compose small scenes and nodes. Do not build a deep inheritance tree.
- A scene declares structure. One script on its root adds behavior.
- Do not build a node tree in `_init()` or `_ready()` when a scene can declare it. The engine instantiates a scene in C++, and "script code like this is [much slower](https://docs.godotengine.org/en/stable/tutorials/best_practices/scenes_versus_scripts.html)".
- Use a scene for a concept of this game. Use a `class_name` script without a scene for logic without nodes, static helpers, and abstract node types that several projects share.

### The Lightest Class

[Nodes cost more](https://docs.godotengine.org/en/stable/tutorials/best_practices/node_alternatives.html) as their behavior grows. Use the first class in this table that fits.

| Class | Use for | Memory |
|---|---|---|
| `RefCounted` | logic and data. The default for a class without a node | counted |
| `Resource` | data that is saved as a file, shared or edited in the inspector | counted |
| `Object` | very many small data structures | you call `free()` |
| `Node` | callbacks, transforms, lifetime in the tree | freed with its parent |

### Autoloads

Default to none. A global object is "responsible for all objects' data", and when any code can call it, ["there's no longer an easy way to find the source of a bug"](https://docs.godotengine.org/en/stable/tutorials/best_practices/autoloads_versus_regular_nodes.html).

1. Keep the capability in the scene that uses it, for example its own `AudioStreamPlayer`.
2. Otherwise use a `static` function on a `class_name` script.
3. Otherwise use a shared custom `Resource`.
4. Use an autoload only for a system with a wide scope that owns its own data and no other object's data: a quest system, the save service, the music. Follow [add-an-autoload.md](../recipes/add-an-autoload.md).

> **Warning.** Never call `free()` or `queue_free()` on an autoload. [The engine crashes](https://docs.godotengine.org/en/stable/tutorials/scripting/singletons_autoload.html).

An autoload is not a true singleton. Code can create a second instance of its script. Do not do that.

## Common Mistakes And Forbidden Patterns

- A `Globals` autoload that collects unrelated state, because a field there is easier than passing a value.
- A node that is only a data record.

## Verification And Proof

- Run each changed scene alone (F6), or instantiate it alone in a [test](../quality/testing.md). It reaches `_ready()` without an error.
- `grep -rnE --exclude-dir=addons --include='*.gd' 'get_parent\(\)|get_node\("(/root|\.\.)|\$"?\.\.' .` prints only calls with a reason.
- Each entry in `[autoload]` in `project.godot` has a written reason.
- For each new scene, answer: who creates it, what does the parent pass in, and what does it signal back?
