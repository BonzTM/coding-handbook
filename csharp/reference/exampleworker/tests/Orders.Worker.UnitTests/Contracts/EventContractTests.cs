using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Schema;

using Orders.Worker.Core.Events;
using Orders.Worker.UnitTests.Fakes;

using Xunit;

namespace Orders.Worker.UnitTests.Contracts;

/// <summary>The envelope and the payloads against the platform fixture and the committed schemas.</summary>
public sealed class EventContractTests
{
    private static JsonElement Fixture => FixtureShape.Load("event.json");

    [Fact]
    public void Fixture_IsAValidOrderPlaced()
    {
        var parsed = CloudEvent.Parse(Bytes(Fixture.GetRawText()));
        var order = OrderPlaced.Parse(parsed.Data);

        Assert.Equal("tenant-1", parsed.TenantId);
        Assert.Equal(new Money(1999, "USD"), order.Total);
    }

    [Fact]
    public void UnknownMembers_AreIgnored()
    {
        var json = JsonNode.Parse(Fixture.GetRawText())!;
        json["newattribute"] = "x";
        json["data"]!["newProperty"] = 1;

        Assert.NotNull(OrderPlaced.Parse(CloudEvent.Parse(Bytes(json.ToJsonString())).Data));
    }

    [Fact]
    public void PublishedEnvelope_HasTheShapeOfTheFixture()
    {
        var parsed = CloudEvent.Parse(Bytes(Fixture.GetRawText()));

        var written = JsonElement.Parse(parsed.ToJson());

        FixtureShape.AssertSame(Fixture, written);
        Assert.Equal(Fixture.GetProperty("time").GetString(), written.GetProperty("time").GetString());
    }

    [Theory]
    [InlineData("id")]
    [InlineData("source")]
    [InlineData("type")]
    [InlineData("subject")]
    [InlineData("time")]
    [InlineData("tenantid")]
    [InlineData("data")]
    public void MissingAttribute_IsInvalid(string attribute)
    {
        var json = JsonNode.Parse(Fixture.GetRawText())!.AsObject();
        json.Remove(attribute);

        Assert.Throws<InvalidEventException>(() => CloudEvent.Parse(Bytes(json.ToJsonString())));
    }

    [Theory]
    [InlineData("")]
    [InlineData("not json")]
    [InlineData("null")]
    [InlineData("[]")]
    public void OtherBody_IsInvalid(string body)
    {
        Assert.Throws<InvalidEventException>(() => CloudEvent.Parse(Bytes(body)));
    }

    [Theory]
    [InlineData("""{}""")]
    [InlineData("""{"orderId":"","total":{"amountMinor":1,"currency":"USD"}}""")]
    [InlineData("""{"orderId":"o","total":null}""")]
    [InlineData("""{"orderId":"o","total":{"amountMinor":-1,"currency":"USD"}}""")]
    [InlineData("""{"orderId":"o","total":{"amountMinor":"1","currency":"USD"}}""")]
    public void InvalidPayload_IsInvalid(string data)
    {
        Assert.Throws<InvalidEventException>(() => OrderPlaced.Parse(JsonElement.Parse(data)));
    }

    [Theory]
    [InlineData(OrderPlaced.EventType, typeof(OrderPlaced))]
    [InlineData(ShipmentRequested.EventType, typeof(ShipmentRequested))]
    public void PayloadSchema_MatchesTheCommittedFile(string eventType, Type payload)
    {
        string schema = EventJsonContext.Default.Options.GetJsonSchemaAsNode(payload).ToJsonString(
            new JsonSerializerOptions { WriteIndented = true, NewLine = "\n" });

        AssertCommitted($"contracts/events/{eventType}.schema.json", schema);
    }

    private static byte[] Bytes(string text) => Encoding.UTF8.GetBytes(text);

    private static void AssertCommitted(string path, string actual, [CallerFilePath] string thisFile = "")
    {
        string file = Path.Combine(Path.GetDirectoryName(thisFile)!, "..", "..", "..", path);
        if (Environment.GetEnvironmentVariable("UPDATE_GOLDEN") == "1")
        {
            File.WriteAllText(file, actual + "\n");
        }

        Assert.True(File.Exists(file), $"{path} is missing. Run the tests with UPDATE_GOLDEN=1.");
        Assert.Equal(File.ReadAllText(file).ReplaceLineEndings("\n").TrimEnd('\n'), actual);
    }
}
