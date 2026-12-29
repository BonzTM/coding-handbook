using System.Text.Json.Nodes;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>Bodies that start from the platform fixture.</summary>
internal static class TestEvents
{
    public static string Placed(string id = "event-1", Action<JsonNode>? change = null)
    {
        var json = JsonNode.Parse(FixtureShape.Load("event.json").GetRawText())!;
        json["id"] = id;
        change?.Invoke(json);
        return json.ToJsonString();
    }
}
