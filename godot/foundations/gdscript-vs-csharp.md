# GDScript Or C#

GDScript is the default. C# is an exception that an ADR approves, because it changes the editor, CI and the platforms that you can ship.

## Default Approach

### Compare

| | GDScript | C# |
|---|---|---|
| Web export | yes | no: ["projects written in C# cannot be exported to the web platform"](https://docs.godotengine.org/en/stable/tutorials/scripting/c_sharp/index.html) |
| Android, iOS | yes | experimental |
| Long computations | typed code uses optimized opcodes, but is interpreted | generally faster |
| Iteration | no build, reload in the editor | a build for each change |
| Libraries | Godot addons | .NET packages and analyzers |
| Tools | one editor | the .NET editor, the .NET SDK that it requires, and an external IDE, also in CI |

If neither is fast enough, for example for SIMD or a C++ library, use GDExtension. That needs its own ADR.

### Questions For The ADR

1. Which system is too slow in typed GDScript? Give the [profiler numbers](../operations/performance-and-profiling.md). "C# is faster" is not an answer, and neither is experience with Unity.
2. Is the web a possible platform? If it is, C# is out.
3. Which .NET library or which knowledge of the team justifies the second toolchain?
4. Which system does C# own, what is its interface, and who maintains it?

If you ship C# on Android or iOS, the ADR accepts the experimental support.

### Versions And CI

- `Godot.NET.Sdk` has the version of the engine, so both move together. Set it in `global.json` under `msbuild-sdks`. Godot 4.8 changed the minimum to [.NET 10](https://docs.godotengine.org/en/stable/tutorials/migrating/upgrading_to_godot_4.8.html). An older `TargetFramework` fails to restore.
- In `tools/pins.env` and `tools/install_godot.sh`, use the `mono` archives of the same release with their checksums. Run `dotnet build` before the `import` stage.

### Mixed Projects

One language for each repository is the default. A mixed one needs the ADR and these rules:

- C# owns a whole named system, such as a simulation. GDScript owns scenes, interface and gameplay. Do not choose the language for each file.
- The ADR lists the C# classes and signals that GDScript can use. There is no other access.
- GDScript calls C#. C# never depends on a GDScript type, and answers with signals. The C# system then runs in tests without a scene, and you can remove it later.
- C# files are PascalCase. Everything else is `snake_case`.
- Tests cover both sides, with [gdUnit4](../quality/testing.md#framework).

### Calls Between The Languages

The [interop rules](https://docs.godotengine.org/en/stable/tutorials/scripting/cross_language_scripting.html):

| Direction | Behavior |
|---|---|
| GDScript calls C# | arguments and results convert automatically |
| C# calls GDScript | `Call()`, `Get()` and `Set()` with strings that no compiler checks. A call without a required argument "will fail silently and won't error out". Use it only at the interface that the ADR names |
| signals | work in both directions: `[Signal]` in C#, `Callable.From()` for handlers. Prefer them |
| inheritance | impossible in both directions |

Do not make many small calls in `_process()` or `_physics_process()`. Each one is resolved at run time. Pass data in batches, or show a profiler capture.

## Verification And Proof

- The ADR answers the four questions and lists the interface.
- The gate checks the style of [both languages](../quality/linting-and-formatting.md).
- CI exports and starts each shipped platform with the .NET editor.
- A test covers each signal and call between the languages. One test shows that the project detects a wrong `Call()`.
- `.Call(`, `.Get(` and `.Set(` appear in C# only in the interface module.
