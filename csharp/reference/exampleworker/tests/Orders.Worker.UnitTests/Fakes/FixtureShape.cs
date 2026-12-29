using System.Runtime.CompilerServices;
using System.Text.Json;

using Xunit;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>
/// Compares real output with a shared example of the suite: the member names and
/// the JSON types, not the values (platform/fixtures/README.md).
/// </summary>
internal static class FixtureShape
{
    public static JsonElement Load(string name, [CallerFilePath] string thisFile = "")
        => JsonElement.Parse(File.ReadAllText(
            Path.Combine(Path.GetDirectoryName(thisFile)!, "..", "platform-fixtures", name)));

    public static void AssertSame(JsonElement expected, JsonElement actual, params string[] extra)
        => Assert.Equal(Describe(expected), [.. Describe(actual).Where(member => !extra.Contains(member.Split(':')[0]))]);

    private static SortedSet<string> Describe(JsonElement element)
        => new(element.EnumerateObject().Select(member => $"{member.Name}:{Kind(member.Value)}"), StringComparer.Ordinal);

    private static JsonValueKind Kind(JsonElement value)
        => value.ValueKind == JsonValueKind.False ? JsonValueKind.True : value.ValueKind;
}
