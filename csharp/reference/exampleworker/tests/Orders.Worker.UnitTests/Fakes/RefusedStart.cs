using System.Reflection;
using System.Runtime.CompilerServices;

using Microsoft.Extensions.Options;

using Xunit;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>
/// Runs the real entry point of the service and returns why it refused to start.
/// WebApplicationFactory cannot do this safely. The program runs on another
/// thread there. It can fail and dispose its host before the factory reads the
/// service provider, and the test then sees ObjectDisposedException.
/// </summary>
internal static class RefusedStart
{
    /// <summary>A program that starts by mistake would run until its shutdown.</summary>
    private static readonly TimeSpan _limit = TimeSpan.FromSeconds(30);

    public static async Task<string> MessageAsync(string environment, params (string Key, string Value)[] settings)
    {
        var program = typeof(Program).Assembly;
        string name = program.GetName().Name!;
        string[] args =
        [
            $"--environment={environment}",
            $"--applicationName={name}",
            $"--contentRoot={ProjectFolder(name)}", // the committed settings files
            "--urls=http://127.0.0.1:0",
            .. settings.Select(setting => $"--{setting.Key}={setting.Value}"),
        ];
        var run = Task.Run(() => program.EntryPoint!.Invoke(
            obj: null, BindingFlags.DoNotWrapExceptions, binder: null, [args], culture: null));

        var error = await Assert.ThrowsAsync<OptionsValidationException>(
            () => run.WaitAsync(_limit, TestContext.Current.CancellationToken));
        return error.Message;
    }

    private static string ProjectFolder(string name, [CallerFilePath] string thisFile = "")
        => Path.GetFullPath(Path.Combine(Path.GetDirectoryName(thisFile)!, "../../../src", name));
}
