using System.Runtime.CompilerServices;

using Microsoft.Extensions.Options;

using NATS.Client.Core;
using NATS.Client.JetStream;
using NATS.Client.JetStream.Models;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;

namespace Orders.Worker.Infrastructure.Messaging;

/// <summary>
/// NATS JetStream behind both messaging ports. It is the only file that knows the
/// broker (csharp/services/eventing-and-messaging.md).
/// </summary>
internal sealed class NatsBroker : IMessageSource, IEventPublisher, IAsyncDisposable
{
    /// <summary>JetStream delivers again when nothing settles the message in this time. It exceeds one attempt.</summary>
    private static readonly TimeSpan _acknowledgeWait = TimeSpan.FromSeconds(30);
    private static readonly TimeSpan _pullWait = TimeSpan.FromSeconds(5);

    private readonly NatsConnection _connection;
    private readonly NatsJSContext _jetStream;
    private readonly BrokerOptions _options;

    private volatile bool _isReceiving;

    public NatsBroker(IOptions<BrokerOptions> options)
    {
        ArgumentNullException.ThrowIfNull(options);
        _options = options.Value;
        _connection = new NatsConnection(new NatsOpts
        {
            Url = _options.Servers,
            Name = _options.Consumer,
            AuthOpts = string.IsNullOrWhiteSpace(_options.CredentialsFile)
                ? NatsAuthOpts.Default
                : new NatsAuthOpts { CredsFile = _options.CredentialsFile },
        });
        _jetStream = new NatsJSContext(_connection);
    }

    /// <summary>True from the time when the consumer exists until a read fails. An idle stream stays true.</summary>
    public bool IsReceiving => _isReceiving;

    public async IAsyncEnumerable<Delivery> ReadAllAsync(
        [EnumeratorCancellation] CancellationToken cancellationToken)
    {
        try
        {
            var consumer = await PrepareConsumerAsync(cancellationToken).ConfigureAwait(false);
            _isReceiving = true;
            while (true)
            {
                var message = await consumer.NextAsync<byte[]>(
                    opts: new NatsJSNextOpts { Expires = _pullWait }, cancellationToken: cancellationToken)
                    .ConfigureAwait(false);
                if (message is null)
                {
                    // A deleted consumer looks like an idle one. This request fails, and the loop makes it again.
                    await consumer.RefreshAsync(cancellationToken).ConfigureAwait(false);
                    continue;
                }

                yield return new NatsDelivery(message);
            }
        }
        finally
        {
            _isReceiving = false;
        }
    }

    public async Task<Backlog> MeasureAsync(CancellationToken cancellationToken)
    {
        var consumer = await _jetStream.GetConsumerAsync(_options.Stream, _options.Consumer, cancellationToken)
            .ConfigureAwait(false);
        long messages = (long)consumer.Info.NumPending + consumer.Info.NumAckPending;
        if (messages == 0)
        {
            return new Backlog(0, null);
        }

        // The first message of this consumer after the ones that are settled.
        var stream = await _jetStream.GetStreamAsync(_options.Stream, cancellationToken: cancellationToken)
            .ConfigureAwait(false);
        var oldest = await stream.GetAsync(
            new StreamMsgGetRequest { Seq = consumer.Info.AckFloor.StreamSeq + 1, NextBySubj = OrderPlaced.EventType },
            cancellationToken).ConfigureAwait(false);
        return new Backlog(messages, oldest.Message.Time);
    }

    public async Task PublishAsync(
        string messageId, string eventType, ReadOnlyMemory<byte> body, CancellationToken cancellationToken)
    {
        int limit = _connection.ServerInfo?.MaxPayload ?? int.MaxValue;
        if (body.Length > limit)
        {
            throw new EventRefusedException($"The event has {body.Length} bytes. The server takes {limit}.");
        }

        var acknowledgement = await _jetStream.PublishAsync(
            eventType,
            body,
            opts: new NatsJSPubOpts { MsgId = messageId },
            headers: new NatsHeaders { ["Content-Type"] = CloudEvent.ContentType },
            cancellationToken: cancellationToken).ConfigureAwait(false);
        if (acknowledgement.Error is { } error)
        {
            // 5xx: the server lacks space or a leader, which says nothing about this event.
            var failure = new NatsJSApiException(error);
            throw error.Code < 500 ? new EventRefusedException("The stream refused the event.", failure) : failure;
        }

        // A duplicate is a success: the broker already has this event.
    }

    public async Task<bool> IsReachableAsync(CancellationToken cancellationToken)
    {
        await _connection.PingAsync(cancellationToken).ConfigureAwait(false);
        return _connection.ConnectionState == NatsConnectionState.Open;
    }

    public ValueTask DisposeAsync() => _connection.DisposeAsync();

    private async Task<INatsJSConsumer> PrepareConsumerAsync(CancellationToken cancellationToken)
    {
        if (_options.CreateStream)
        {
            await _jetStream.CreateOrUpdateStreamAsync(
                new StreamConfig(_options.Stream, ["orders.>", "fulfillment.>"]), cancellationToken)
                .ConfigureAwait(false);
        }

        var config = new ConsumerConfig(_options.Consumer)
        {
            FilterSubject = OrderPlaced.EventType,
            AckPolicy = ConsumerConfigAckPolicy.Explicit,
            AckWait = _acknowledgeWait,
            MaxAckPending = _options.MaxInFlight,
            MaxDeliver = -1, // DeliveryHandler counts the attempts. The broker would drop the message without a dead letter.
        };
        return await _jetStream.CreateOrUpdateConsumerAsync(_options.Stream, config, cancellationToken)
            .ConfigureAwait(false);
    }

    private sealed class NatsDelivery(INatsJSMsg<byte[]> message)
        : Delivery(message.Data ?? [])
    {
        public override Task AcknowledgeAsync(CancellationToken cancellationToken)
            => message.AckAsync(new AckOpts { DoubleAck = true }, cancellationToken).AsTask();

        public override Task ReturnAsync(TimeSpan delay, CancellationToken cancellationToken)
            => message.NakAsync(new AckOpts { NakDelay = delay }, cancellationToken).AsTask();
    }
}
