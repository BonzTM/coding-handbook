# Observability

What a released game records, what it sends, and who agreed to it. You cannot reach the computer of a player, so decide this before the first release.

## Default Approach

### Local Log

| Setting | Value | Reason |
|---|---|---|
| `application/config/version` | the release version | each report starts with it |
| `debug/file_logging/enable_file_logging.pc` | `true` (default) | writes `user://logs/godot.log` and keeps five sessions |
| `debug/settings/gdscript/always_track_call_stacks` | `true` | without it, a release build logs a script error without a call stack |

- At start, print the name and version of the game. `./verify.sh` looks for this line in the exported build.
- Use `push_error()` for a failure that a developer must see. It reaches the log at once. `print()` in a release build can stay in a buffer until the exit.
- Log an error once, where the code handles it. Do not log in `_process()`.
- Never log a login token, a chat message or a save file.
- Give the player a button that opens the folder: `OS.shell_open(ProjectSettings.globalize_path("user://logs"))`.

### Crash Reports

1. At start, read the newest rotated log. `Program crashed with signal` shows that the last session crashed.
2. Ask the player before you send it. Show what you send.
3. Remove the home directory from the text. A `user://` path contains the account name.
4. Send the version, platform, renderer and the log.

The official export templates [have no debug symbols](https://docs.godotengine.org/en/stable/tutorials/scripting/logging.html), so a native backtrace has no function names. To read native crashes, build templates with symbols and keep the symbols of each release. That needs an ADR.

To report script errors during play, register a `Logger` with `OS.add_logger()` in the `_init()` of an autoload. Godot calls it from several threads, so protect its state with a `Mutex`. Do not print or push an error inside it.

### Telemetry And Remote Values

The [game design handbook](../../game-design/operations/live-tuning-and-telemetry.md) decides which events exist. In Godot:

- One autoload owns the queue and the only `HTTPRequest` for events. Gameplay reports facts to it with signals.
- Limit the queue. When it is full, drop the oldest event. The game never waits for telemetry.
- Send nothing before the player agrees. When the player withdraws, delete the queue.
- Set `timeout` and `body_size_limit` on each [`HTTPRequest`](https://docs.godotengine.org/en/stable/classes/class_httprequest.html). The defaults are "never" and "no limit".
- Commit a default and a range for each remote value, and clamp what you receive. The game starts and plays without a network.
- A key inside the game is public. Give it only the right to add events.

### Servers

A dedicated server or a web backend is a service. The [platform contract](../../platform/operations.md) owns its logs, probes and shutdown. Set `application/run/flush_stdout_on_print` to `true`, so that the log collector gets each line of a Godot server.

## Verification And Proof

- Cause a script error in a release build. The log has the version and a call stack.
- Send `kill -SEGV` to a running build and start it again. It offers a report, and the text has no account name.
- Block the network. The game plays normally, and the queue stays inside its limit.
- Decline telemetry. A proxy shows that the game sends nothing.
