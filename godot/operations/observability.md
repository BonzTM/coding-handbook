# Observability

How a shipped build tells the team what went wrong, and what it may send.

## Default Approach

A game runs on a computer that you cannot reach. Decide before the first release what it records, what it sends and who agreed to it.

### Local Log

| Setting | Value | Reason |
|---|---|---|
| `application/config/version` | the release version | every report starts with it |
| `debug/file_logging/enable_file_logging.pc` | `true` (default) | writes `user://logs/godot.log` and keeps five sessions |
| `debug/settings/gdscript/always_track_call_stacks` | `true` | release builds otherwise log a script error without a call stack |

- At start, print the game name and version. `./verify.sh` checks this line in the exported build.
- Use `push_error()` for a failure that a developer must see. It goes to the log at once. `print()` in a release build can stay in a buffer until exit.
- Log an error once, where the code handles it. Do not log in `_process()`.
- Give the player a button that opens the log folder: `OS.shell_open(ProjectSettings.globalize_path("user://logs"))`.

### Crash Reports

1. At start, read the newest rotated log. The text `Program crashed with signal` shows that the last session crashed.
2. Ask the player before you send it. Show what you send.
3. Remove the home directory from the text. A `user://` path contains the account name.
4. Send the version, platform, renderer and the log to your service.

The official export templates have no debug symbols, so a native backtrace has no function names (`docs.godotengine.org/en/stable/tutorials/scripting/logging.html`). To read native crashes, build templates with symbols and keep the symbols of each release. Record that choice in an ADR.

To report script errors during play, register a custom `Logger` with `OS.add_logger()` in the `_init()` of an autoload. Godot calls it from several threads, so protect its state with a `Mutex`. Do not print or push an error inside it.

### Telemetry And Remote Values

The [game design handbook](../../game-design/operations/live-tuning-and-telemetry.md) owns which events exist and why. In Godot:

- One autoload owns the queue and the only `HTTPRequest` for events. Gameplay reports facts to it through signals.
- Bound the queue. When it is full, drop the oldest event. The game never waits for telemetry.
- Send nothing before consent. When consent ends, delete the queue.
- Set `HTTPRequest.timeout` and `body_size_limit` on each request node. The defaults are "never" and "no limit" (`docs.godotengine.org/en/stable/classes/class_httprequest.html`).
- Commit a default and a range for each remote value. Clamp the received value. The game starts and plays without the network.
- A key in the game is public. Give it only the right to add events.

### Servers

A dedicated server or a web backend is a service. It follows the [platform operations contract](../../platform/operations.md) for logs, probes and shutdown. Set `application/run/flush_stdout_on_print` to `true` for a Godot server, so that the log collector gets each line.

## Common Mistakes And Forbidden Patterns

- A crash report that goes out without a question.
- A log with a login token, a chat message or a save file.
- An `HTTPRequest` with no timeout.
- A release that nobody can match to a commit.

## Verification And Proof

- In a release build, cause a script error. Confirm that the log has the version and a call stack.
- Send `kill -SEGV` to a running build and start it again. Confirm that it offers a report and that the text has no account name.
- Block the network. Confirm that the game plays normally and the queue stays bounded.
- Decline consent. Confirm with a proxy that the game sends nothing.
