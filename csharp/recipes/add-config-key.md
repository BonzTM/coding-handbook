# Recipe: Add Config Key

Use this for a new setting: a timeout, a limit, a flag or a secret. [configuration.md](../foundations/configuration.md) has the rules.

## Files To Touch

- the options class of the area, or a new `<Section>Options.cs` beside the code that uses it
- the registration, for a new class only
- `appsettings.json`
- the table in the project README
- the manifest, if the deployment sets it
- a test

## Steps

1. Add a typed property. Use `TimeSpan` for a time, `Uri` for an address, an enum for a choice.
2. Give the default in the initializer of the property, and nowhere else in the code. `appsettings.json` repeats it, so that an operator sees every key. A required value has no default.
3. Validate it with an attribute: `[Required]`, `[Range]`, `[Url]`. For a rule over two keys, write an `IValidateOptions<T>` that names both. Never repair a wrong value silently.
4. Register a new class once:

   ```csharp
   builder.Services.AddOptions<FulfillmentOptions>()
       .BindConfiguration(FulfillmentOptions.SectionName)
       .ValidateDataAnnotations()
       .ValidateOnStart();
   ```

5. For a secret: `[Required]`, an empty value in `appsettings.json`, and "yes" in the secret column of the README. Locally it comes from `dotnet user-secrets`, and in production from the secret store ([security.md](../operations/security.md#secrets)). Decide how a new value reaches the process.
6. Inject `IOptions<T>`.

## Invariants To Preserve

- One place reads the key.
- A wrong value stops the start, before the listener opens. The message names the key, never the value of a secret.
- The options class, `appsettings.json` and the README agree on the name and the default.
- A renamed key breaks deployments. Read the old one for one release, and announce it.

## Proof

- A test for the default, for an environment variable in the form `Fulfillment__DispatchTimeout`, and for a value outside the range.
- A test that starts the program without a required value ([`RefusedStart`](../quality/testing.md#transport-tests-with-webapplicationfactory)) and sees the name in the `OptionsValidationException`.
- `pwsh ./verify.ps1`
