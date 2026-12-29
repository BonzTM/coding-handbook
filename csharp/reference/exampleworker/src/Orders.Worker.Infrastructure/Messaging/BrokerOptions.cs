using System.ComponentModel.DataAnnotations;

using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Options;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>The NATS connection and the names on the server.</summary>
public sealed class BrokerOptions
{
    public const string SectionName = "Broker";

    /// <summary>One or more addresses with commas: nats://host:4222, or tls://host:4222 to require TLS.</summary>
    [Required(ErrorMessage = "Broker:Servers is required.")]
    public string Servers { get; init; } = string.Empty;

    /// <summary>Path of the NATS credentials file. Required outside Development and Test.</summary>
    public string CredentialsFile { get; init; } = string.Empty;

    /// <summary>The stream that holds the events. The platform team owns it.</summary>
    [Required]
    public string Stream { get; init; } = "EVENTS";

    /// <summary>The durable consumer. This worker owns it and updates it at every start.</summary>
    [Required]
    public string Consumer { get; init; } = "orders-worker";

    /// <summary>
    /// Messages that all replicas together may hold unsettled. The value 1 keeps
    /// the order of events. A larger value gives throughput and loses the order.
    /// </summary>
    [Range(1, 1_000)]
    public int MaxInFlight { get; init; } = 1;

    /// <summary>Creates the stream at the start. Only for Development and Test.</summary>
    public bool CreateStream { get; init; }
}

/// <summary>Refuses an anonymous connection outside Development and Test (platform/security.md, Secure Start).</summary>
internal sealed class BrokerOptionsValidator(IHostEnvironment environment) : IValidateOptions<BrokerOptions>
{
    public ValidateOptionsResult Validate(string? name, BrokerOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (environment.IsDevelopment() || environment.IsEnvironment("Test"))
        {
            return ValidateOptionsResult.Success;
        }

        if (string.IsNullOrWhiteSpace(options.CredentialsFile))
        {
            return ValidateOptionsResult.Fail("Broker:CredentialsFile is required outside Development and Test.");
        }

        return options.CreateStream
            ? ValidateOptionsResult.Fail("Broker:CreateStream is only for Development and Test.")
            : ValidateOptionsResult.Success;
    }
}
