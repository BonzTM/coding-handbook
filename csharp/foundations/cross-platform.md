# Cross-Platform

How one codebase behaves the same on Windows, Linux and macOS, and in a Linux container. CI runs the gate on all three. A green build on one system proves nothing about the others.

## Default Approach

### Paths And Names

- Build a path with `Path.Combine` or `Path.Join`. Use `/` only for URLs, MSBuild items and paths in a container. Compare paths after `Path.GetFullPath`.
- Linux distinguishes letter case, Windows and macOS usually do not. Write each reference exactly like the file name. No two names differ only in case.
- To change only the case of a name, use `git mv` twice. A system that ignores case can lose a single step.
- Do not use the names that Windows reserves: `aux`, `con`, `nul`, `prn`, `com1` to `com9`, `lpt1` to `lpt9`, with any extension. Windows cannot check out such a repository.
- Keep paths short. Some Windows tools stop at 260 characters.
- Use `Path.GetTempPath()` with `Path.GetRandomFileName()`, and `Environment.GetFolderPath(...)` for data of a user. Never write `/tmp` or `C:\`.

### Line Endings

[.gitattributes](../templates/.gitattributes) sets LF for source files, and CRLF for `.cmd` and `.bat` only. [.editorconfig](../templates/.editorconfig) says the same. The format stage of the gate fails on a difference. No setting on a machine is necessary.

### Scripts

- PowerShell 7 is the only script runtime. A Bash script in the gate does not run on Windows. Do not add `.cmd` or `.bat` files, except for a tool that exists only on Windows.
- Use `Join-Path` and `$PSScriptRoot` for paths.
- The [Makefile](../templates/Makefile) only calls `verify.ps1`.

### Signals

- The host translates SIGTERM, Ctrl+C and the close events of Windows into one shutdown ([cancellation-and-async.md](cancellation-and-async.md#graceful-shutdown-and-draining)).
- For another signal, such as SIGHUP, use `PosixSignalRegistration` in Infrastructure, and describe what Windows does in its place. Never call the native functions.
- Report a result with an exit code.

### Open Files

Windows cannot delete, move or open again a file that is still open. A test that fails only there usually has a missing `Dispose`.

```csharp
await using (var stream = File.Create(exportPath))
{
    await JsonSerializer.SerializeAsync(stream, report, ReportContext.Default.Report, cancellationToken);
}

File.Move(exportPath, finalPath); // the stream is closed here
```

A test deletes its files in `Dispose`, not after an assertion that can fail.

### Culture And Strings

- Read and write data for machines with `CultureInfo.InvariantCulture`. With a German culture, `1.5.ToString()` gives `1,5`.
- State the comparison: `StringComparison.Ordinal` for IDs, keys and paths, `OrdinalIgnoreCase` where the contract ignores case, for example HTTP headers. A comparison by culture is for display only. CA1305, CA1307 and CA1310 fail the build without a choice.
- Keep `InvariantGlobalization` off for a service with text of users. The image then needs ICU ([deployment.md](../operations/deployment.md#runtime-image)).
- Use IANA names for time zones ([time.md](time.md#time-zones)).

### Processes

```csharp
var start = new ProcessStartInfo("dotnet") { UseShellExecute = false, RedirectStandardOutput = true };
start.ArgumentList.Add("ef");
start.ArgumentList.Add(migrationName);
```

- Put each argument into `ArgumentList`. A command text for a shell needs different quotes on each system, and it lets input run as a command.
- Write the name without `.exe`.
- Wait with `WaitForExitAsync` and a token with a timeout. Read the redirected output, or the process stops when the buffer is full.

## Common Mistakes And Forbidden Patterns

- A fixed separator or root in a path.
- A letter case that only Windows accepts.
- `ToString()` or `Parse` on a number or a date without a culture.
- `cmd /c` or `/bin/sh -c` with input in the text.
- A test that is skipped on one system without a reason and an issue.

## Verification And Proof

- CI runs `pwsh ./verify.ps1` on Linux, Windows and macOS. Linux finds a wrong case, and Windows finds open files and separators.
- Tests with temporary files, processes and time zones pass on all three.
