# Configuration

How settings reach the code, and how a bad one stops the start.

## Default Approach

- Only `Program.cs` and the registration methods touch `IConfiguration`. All other code takes a typed options class.
- The last source wins: `appsettings.json`, `appsettings.<Environment>.json`, user secrets (Development only), environment variables, command line.
- An environment variable replaces a key with two underscores: `Payments__BaseAddress` for `Payments:BaseAddress`. A workstation, CI and production all use this way.

### Files

| File | Holds |
|---|---|
| `appsettings.json` | every key, with a value that is safe in production, because every environment loads it. A required value stays empty, so that the start fails until the deployment sets it. No secret. |
| `appsettings.Development.json` | workstation values only: the local connection string and the authentication opt-out |
| user secrets | secrets of one developer. `UserSecretsId` in the project file may be committed. |

- Do not commit a file for staging or production. The deployment sets those values.
- Without `ASPNETCORE_ENVIRONMENT`, a process has the rules of production. `dotnet run` takes `Development` from `Properties/launchSettings.json`. The published service does not have that file.
- The README has a table of all keys with the form of the environment variable.

### Options Classes

```csharp
public sealed class PaymentsOptions
{
    public const string SectionName = "Payments";

    [Required, Url]
    public string BaseAddress { get; init; } = string.Empty;

    [Range(typeof(TimeSpan), "00:00:01", "00:01:00")]
    public TimeSpan Timeout { get; init; } = TimeSpan.FromSeconds(3);
}

builder.Services.AddOptions<PaymentsOptions>()
    .BindConfiguration(PaymentsOptions.SectionName)
    .ValidateDataAnnotations()
    .ValidateOnStart();
```

- Write one class for each section, named `<Section>Options`. Group related keys.
- `ValidateOnStart` stops the process before the listener opens, and the message names the key. Without it, the first request fails.
- A duration is a `TimeSpan`, never a number.
- Mark secrets in the table, and keep them apart from tuning values.
- A setting that weakens security needs a validator that takes `IHostEnvironment` and refuses it outside Development and Test. Copy `AuthOptionsValidator` or `DatabaseOptionsValidator` from [exampleservice](../reference/exampleservice/README.md). The [secure start rules](../../platform/security.md#secure-start) say why.
- Follow [add-config-key.md](../recipes/add-config-key.md).

### Options Lifetimes

| Type | Use |
|---|---|
| `IOptions<T>` | the default. The value is fixed at startup, and a change needs a restart. |
| `IOptionsMonitor<T>` | a value that must change at run time, such as a flag |
| `IOptionsSnapshot<T>` | almost never. It is scoped, so a singleton cannot take it. |

### Feature Flags

A property of an options class is the default flag. A restart changes it.

When a flag must change without a restart, for a gradual rollout or a kill switch, put it behind a typed accessor:

```csharp
monitor.OnChange(next =>
{
    if (IsValid(next))
    {
        Volatile.Write(ref _current, next); // the complete snapshot at once
    }
    else
    {
        LogRejected();                      // keep the last good one
    }
});

public bool NewCheckoutFlow => Volatile.Read(ref _current).NewCheckoutFlow;
```

- Replace the snapshot, and never change a live one. A reader would see half of a change.
- The accessor validates. The callback must never throw.
- Only files reload. An environment variable needs a restart, so such a flag is static.
- Callers use the accessor, not the key. The name, the type and the default then exist once.
- Plan the removal when you add the flag. The work ends when the flag and the dead branch are deleted. A forgotten flag is an untested path.
- A flag service is a dependency with its own outages. Use one only for targeting or percentages, with an ADR and a static fallback ([framework-selection.md](../decisions/framework-selection.md)).

## Common Mistakes And Forbidden Patterns

- `IConfiguration` or `Environment.GetEnvironmentVariable` in an endpoint, a repository or a worker.
- A default for a required value that is missing. The start must fail.
- A secret in an `appsettings` file.
- A development opt-out in `appsettings.json`. The image ships that file, so the opt-out becomes the production default.
- `IOptionsMonitor<T>` everywhere, in case it helps later.

## Verification And Proof

- Start the host with a required value removed. It throws an `OptionsValidationException` that names the key.
- Start it with `UseEnvironment("Production")` and the committed files, once with authentication off and once without an issuer. Both fail.
- Test each range and format of an options class, and that an environment variable wins over the file.
- For a dynamic flag: a bad reload keeps the last snapshot, and parallel readers never see a mixture.
- The table in the README and `appsettings.json` list the same keys.
- Run `pwsh ./verify.ps1`.
