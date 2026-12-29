# Recipe: Add CLI Command

Use this for a new command or option of a command-line tool. A new tool starts from the `library` shape, with `System.CommandLine` and a second project for the executable.

## Files To Touch

- `src/Orders.Cli/Commands/<Name>Command.cs` and `src/Orders.Cli/Program.cs`
- `src/Orders.Core/` — the behavior
- `tests/`, and the README when the usage changes

## Steps

1. Write the command. It declares its options, calls Core and returns an exit code:

   ```csharp
   var orderId = new Option<Guid>("--order-id") { Description = "Order to cancel.", Required = true };
   var cancel = new Command("cancel", "Cancel an order.") { orderId };
   cancel.SetAction(async (result, cancellationToken) =>
       await canceller.CancelAsync(result.GetValue(orderId), cancellationToken) ? 0 : 1);
   ```

2. Add it to the root: `root.Subcommands.Add(cancel);`. `Program.cs` ends with `return await root.Parse(args).InvokeAsync();`.
3. Write the result to standard output and every message to standard error. Another program can then read the result.
4. Return 0 for success, 1 for a failure, and 2 or more for cases that a script must distinguish. The library returns 1 for wrong arguments.
5. Read a secret from an environment variable, a file or standard input, never from an option. Options appear in the process list and in the shell history.
6. Ask before a command deletes data, and offer `--yes` for scripts.

## Invariants To Preserve

- No rule in the command class.
- The names of options and the exit codes are a contract.
- Every action uses its `CancellationToken`, so Ctrl+C works.
- `--help` and `--version` work.

## Proof

- A test parses the arguments, and `Errors` is not empty for a missing or wrong option.
- One successful and one failing run of the built program, with the exit code and both output streams.
- `pwsh ./verify.ps1`
