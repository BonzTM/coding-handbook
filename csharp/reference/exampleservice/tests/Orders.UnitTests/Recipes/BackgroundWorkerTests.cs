using System.Threading.Channels;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Logging.Abstractions;

using Xunit;

namespace Orders.UnitTests.Recipes;

/// <summary>The loop of csharp/recipes/add-background-worker.md, and the tests that it asks for.</summary>
public sealed class BackgroundWorkerTests
{
    private readonly PendingEmails _emails = new();
    private readonly FakeSender _sender = new();

    /// <summary>A reader returns everything that waits, also after the stop. The loop must check the token itself.</summary>
    [Fact]
    public async Task Stop_FinishesTheItemInProgress_AndStartsNoOther()
    {
        var token = TestContext.Current.CancellationToken;
        for (int i = 0; i < 6; i++)
        {
            await _emails.WriteAsync(new ConfirmationEmail($"order-{i}"), token);
        }

        using var service = CreateService();
        await service.StartAsync(token);
        await _sender.Entered.Task.WaitAsync(token);

        var stopping = service.StopAsync(token);
        _sender.Release.SetResult();
        await stopping;

        Assert.Equal(["order-0"], _sender.Sent);
    }

    [Fact]
    public async Task FailedItem_DoesNotStopTheNextOne()
    {
        var token = TestContext.Current.CancellationToken;
        _sender.Release.SetResult();
        _sender.Broken = "order-0";
        await _emails.WriteAsync(new ConfirmationEmail("order-0"), token);
        await _emails.WriteAsync(new ConfirmationEmail("order-1"), token);
        _emails.Complete();

        using var service = CreateService();
        await service.StartAsync(token);
        await service.ExecuteTask!.WaitAsync(token);

        Assert.Equal(["order-1"], _sender.Sent);
    }

    private EmailService CreateService()
    {
        var services = new ServiceCollection().AddSingleton<IEmailSender>(_sender).BuildServiceProvider();
        return new EmailService(
            _emails,
            services.GetRequiredService<IServiceScopeFactory>(),
            TimeProvider.System,
            NullLogger<EmailService>.Instance);
    }

    private sealed class FakeSender : IEmailSender
    {
        public TaskCompletionSource Entered { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public TaskCompletionSource Release { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public string? Broken { get; set; }

        public List<string> Sent { get; } = [];

        public async Task SendAsync(ConfirmationEmail email, CancellationToken cancellationToken)
        {
            Entered.TrySetResult();
            await Release.Task.WaitAsync(cancellationToken);
            if (email.OrderId == Broken)
            {
                throw new InvalidOperationException("The mail server refused it.");
            }

            Sent.Add(email.OrderId);
        }
    }
}

public sealed record ConfirmationEmail(string OrderId);

public interface IEmailSender
{
    Task SendAsync(ConfirmationEmail email, CancellationToken cancellationToken);
}

public sealed class PendingEmails
{
    private readonly Channel<ConfirmationEmail> _channel =
        Channel.CreateBounded<ConfirmationEmail>(new BoundedChannelOptions(capacity: 1_000)
        {
            FullMode = BoundedChannelFullMode.Wait,
            SingleReader = true,
        });

    public ValueTask WriteAsync(ConfirmationEmail email, CancellationToken cancellationToken)
        => _channel.Writer.WriteAsync(email, cancellationToken);

    public void Complete() => _channel.Writer.Complete();

    public IAsyncEnumerable<ConfirmationEmail> ReadAllAsync(CancellationToken cancellationToken)
        => _channel.Reader.ReadAllAsync(cancellationToken);
}

public sealed partial class EmailService(
    PendingEmails emails, IServiceScopeFactory scopes, TimeProvider time, ILogger<EmailService> logger) : BackgroundService
{
    private static readonly TimeSpan _itemTimeout = TimeSpan.FromSeconds(10);

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        await foreach (var email in emails.ReadAllAsync(stoppingToken))
        {
            stoppingToken.ThrowIfCancellationRequested(); // the reader returns all waiting items first
            try
            {
                using var timeout = new CancellationTokenSource(_itemTimeout, time);
                await using var scope = scopes.CreateAsyncScope();
                await scope.ServiceProvider.GetRequiredService<IEmailSender>().SendAsync(email, timeout.Token);
            }
#pragma warning disable CA1031 // The loop is the boundary. One failed item must not stop the others.
            catch (Exception exception)
#pragma warning restore CA1031
            {
                LogSendFailed(exception);
            }
        }
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "sending failed")]
    private partial void LogSendFailed(Exception exception);
}
