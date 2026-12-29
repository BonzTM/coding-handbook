# Testing

How to prove that a change works, and how to keep the tests fast and honest.

## Default Approach

Use xUnit v3 with plain `Assert`. Copy the setup of a test project from a [reference](../reference/exampleservice/README.md). Test the public contract as a caller uses it.

| Test | Proves | Tool | Where |
|---|---|---|---|
| unit | rules, parsing, edge cases | `[Fact]`, `[Theory]` | `<App>.UnitTests` |
| transport | the pipeline from request to response | `WebApplicationFactory`, fakes behind the ports | `<App>.UnitTests` |
| contract | exact bytes of a payload | golden files | `<App>.UnitTests` |
| integration | SQL, constraints, transactions, migrations, broker | Testcontainers | `<App>.IntegrationTests` |
| property | an invariant over many inputs | FsCheck, with an ADR | `<App>.UnitTests` |
| benchmark | a performance claim | BenchmarkDotNet, with an ADR | its own project |
| end to end | one or two important journeys | the published image | release |

### Write A Test

1. Write the test. See it fail for the expected reason.
2. Make it pass.
3. Break the new code once, and confirm that the test fails again. A test that cannot fail proves nothing.

- Name it `Method_Scenario_Expectation`, for example `Cancel_AlreadyShipped_ReturnsConflict`. Failures then group by the member. Use one style in a repository.
- Write one class for each type or endpoint: `<Subject>Tests`, in the namespace of the source.
- Use a `[Theory]` when all cases share the same steps: `[InlineData]` for simple values, `TheoryData<T>` for objects. Write separate facts when the setup differs.
- Do not make a private helper public for a test. Change the design until a public boundary reaches the behavior. `InternalsVisibleTo` names the matching test project only.
- Every input is finite. A test for a size limit sends a body a little over the limit. An endless body takes the machine down on the day when the limit breaks.

### Running Tests

[global.json](../templates/global.json) selects the Microsoft.Testing.Platform runner. It replaces VSTest.

```bash
dotnet test --project tests/Orders.UnitTests
dotnet test --project tests/Orders.UnitTests --filter-class '*OrderServiceTests'
```

- Filter with `--filter-class '*Name'` or `--filter-method '*Name'`. A filter that matches no test fails with exit code 8.
- Pass runner options directly. Do not put `--` before them.
- The project split separates fast and slow tests. Do not use traits for it. A forgotten trait hides a test.

### Test Doubles

Write a small fake that implements the port: a dictionary, a list, a delegate property. Assert on the result, not on the calls. A test of the calls fails on a harmless refactoring and passes on a real defect.

- Use NSubstitute only for a wide interface that you do not own. Do not script `Received(1)` for every call.
- Moq and FluentAssertions are forbidden, also with an ADR ([reasons](../decisions/framework-selection.md)). `Assert.Equivalent` compares object graphs.
- For an outbound client, use a fake `HttpMessageHandler` or a stub server. A fake of the client itself proves nothing about the request.
- Put a fake or a builder into `<App>.TestUtilities` when two test projects need it.

### Assertions

- `Assert.Equal` compares values and sequences. Sort first when the order is not part of the contract.
- Check the type and the properties of an exception, never its message.
- Check the status, the content type and the fields of an HTTP answer, not parts of the text.

### Determinism And Parallelism

xUnit runs the classes in parallel. Keep that.

- Never wait with `Task.Delay` or `Thread.Sleep`. It is too short on a slow machine, or it wastes time. Wait for a signal: a `TaskCompletionSource` that the fake completes, the task of the worker, or the end of a channel.
- Where only a condition is visible, for example in another process, poll it with a short delay and the token of the test.
- Pass `TestContext.Current.CancellationToken` to every call. The runner can then stop a hanging test.
- Do not change process state: environment variables, the culture, the current directory, statics. A test that must do it gets a collection with `DisableParallelization = true` and a comment. Do not turn parallel runs off for the assembly.
- Seed `Random`, or inject it.
- The tests pass on three systems. Use `Path.Combine`, ordinal and invariant comparisons, `ReplaceLineEndings("\n")` and exact file names ([cross-platform.md](../foundations/cross-platform.md)).

### Clock Control

Inject `TimeProvider`, and use `FakeTimeProvider`. `Advance` fires timers and ends delays, so a test of a one-hour outage takes milliseconds.

```csharp
clock.Advance(TimeSpan.FromMinutes(16)); // the reservation lives 15 minutes
Assert.True(await service.IsExpiredAsync("order-1", token));
```

- `DateTime.UtcNow` in a test is a defect, also when it passes. An integration test may use it for a stored time that it does not compare.
- Code on another thread needs time to react to `Advance`. Wait for its result, not for a number of yields.

### Transport Tests With WebApplicationFactory

```csharp
builder.ConfigureTestServices(services =>
{
    services.Replace(ServiceDescriptor.Singleton<IOrderRepository>(Repository));
    services.Replace(ServiceDescriptor.Singleton<IIdempotencyRunner>(new InMemoryIdempotencyRunner()));
    services.Replace(ServiceDescriptor.Singleton<TimeProvider>(Time));
});
```

- `ConfigureTestServices` runs after `Program.cs`, and its name says for whom it is.
- Test every error branch of an endpoint: validation, not found, conflict, denied.
- Send raw JSON. A serialized DTO hides a change of the contract.
- Call `UseKestrel(0)` for the body limit and the drain. The test server has neither.
- `TestIssuer` in the [reference](../reference/exampleservice/README.md) mints tokens for the real JwtBearer handler, without a network.
- `Program.cs` ends with `public partial class Program;`, because the factory needs a public type.
- Stop the host before you dispose a fake that it uses: call `base.Dispose` first. A background service can still use the fake, and the test then fails only sometimes.
- Do not test a refused start with the factory. The program can dispose its host before the factory reads it, and the test then sometimes gets `ObjectDisposedException`. Run the entry point itself, as `RefusedStart` in the [reference](../reference/exampleservice/tests/Orders.UnitTests/Fakes/RefusedStart.cs) does.

### Integration Defaults

```csharp
private readonly PostgreSqlContainer _container =
    new PostgreSqlBuilder("postgres:19.0-alpine") // the image of docker-compose.yml
        .Build();
```

- Test database code on PostgreSQL with the committed migrations. The InMemory provider translates no query, checks no constraint and has no transaction.
- Start one container for the assembly, with an assembly fixture. Give each test its own tenant, keys or database. One container for each test is slow.
- Connect as the user of the application, not as the owner of the schema. A test with the owner does not notice a missing right.
- Prove what only the database has: a unique constraint, a rollback, a lost commit, two transactions at the same time.
- `-Integration` runs these projects. Without Docker, the run fails. A skipped test looks like a passed one.
- For events, follow [the proof list](../services/eventing-and-messaging.md#verification-and-proof).

### Golden Files

- Put a short expected text into the test as a raw string. Use a file in `TestData/` for a long one.
- Write the file with `UPDATE_GOLDEN=1`, never by hand. The test writes the source file, not the copy in the output folder.
- Compare with normalized line endings.
- Review a changed golden file as a changed contract.
- The Verify library needs an ADR and many snapshots.
- Keep a fixture small, named for its case, and free of secrets and personal data. Build variants of a valid object with a factory such as `TestOrders.Canonical(o => ...)`.

### Resources And Leaks

.NET has no leak detector for tests. Three layers replace it:

1. The analyzers CA2000, CA1001 and CA2213 find a missing `Dispose` ([linting.md](linting.md)).
2. Tests dispose everything they open. Windows cannot delete an open file, so a leak shows there as a random failure.
3. Every type that owns background work has a stop test: start it, stop it, and assert that it ends and what happens to the item in progress.

Use `IAsyncLifetime` for asynchronous setup. Never block in a constructor, and never write `async void`.

### Coverage

```bash
dotnet test --project tests/Orders.UnitTests --coverage --coverage-output-format cobertura
```

- Coverage is a map of untested code, not a target. It is not part of the gate.
- These paths must have tests: Core, every error mapping, and every parser of untrusted input.
- Do not write tests for wiring, migrations, generated code or simple properties.
- Coverage of a change does not go down. The reviewer checks it.
- `Microsoft.Testing.Extensions.CodeCoverage` works with the runner, and every unit-test project has it. Coverlet is not the default.

### Property And Mutation Tests

- A property test suits a parser, an encoder, a comparer or a state machine: `Parse(Format(x)) == x`. Keep each found failure as a normal fact.
- `dotnet stryker` changes the code and shows assertions that notice nothing. Run it on Core now and then. It is too slow for the gate, and it needs an ADR.

### Benchmarks, Load And Soak

| Question | Tool | Rule |
|---|---|---|
| Is this code faster? | BenchmarkDotNet with `[MemoryDiagnoser]` | Release build, before and after on the same machine. Never a `Stopwatch` loop, and never a time limit in a unit test. |
| Where does the time go? | `dotnet-trace`, `dotnet-counters`, `dotnet-gcdump` | Release build. Agree on profiling in production with the owner. |
| Does it hold the target load? | a load tool that an ADR names | Before a new objective, a launch or a change of the hot path. Measure percentiles and errors with a realistic mix. |
| Does it leak slowly? | the same load for hours | Watch the queue of the thread pool, the timers, the heap and the working set. A flat line is the proof. |

Run them on demand, outside the test projects. Write the numbers next to the [objectives](../../platform/process/operability.md).

### End-To-End Tests

- Keep one or two. They prove the wiring of the built image, and unit tests prove the behavior.
- Start the image with [docker-compose.yml](../templates/docker-compose.yml). Ask both probes and one important route. Send SIGTERM during a slow request.
- Run them before a release ([release.md](../checklists/release.md)).

## Common Mistakes And Forbidden Patterns

- A fake for every boundary, so that no test uses a real one.
- A test that repeats the mock.
- A sleep in place of a signal.
- `.Result` or `.Wait()` in a test.
- A golden file that somebody edited.
- An integration test that is skipped without Docker.
- A type with background work and no stop test.
- A coverage number as the goal.

## Verification And Proof

- `pwsh ./verify.ps1` runs the unit, transport and contract tests.
- `pwsh ./verify.ps1 -Integration` adds the containers.
- The new test failed before the change.
- The proof matches the risk. A migration, a retry or a permission needs more than a unit test.
