using System.Net;
using System.Net.Sockets;

namespace Orders.IntegrationTests;

/// <summary>
/// Stands between the service and PostgreSQL, so that one test can take the
/// database away while the other tests still use it.
/// </summary>
internal sealed class DatabaseProxy : IAsyncDisposable
{
    private readonly CancellationTokenSource _cut = new();
    private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
    private readonly DnsEndPoint _database;
    private readonly Task _accepting;

    public DatabaseProxy(string host, int port)
    {
        _database = new DnsEndPoint(host, port);
        _listener.Start();
        _accepting = AcceptAsync();
    }

    public int Port => ((IPEndPoint)_listener.LocalEndpoint).Port;

    /// <summary>Ends every connection and refuses new ones.</summary>
    public async Task CutAsync()
    {
        await _cut.CancelAsync();
        _listener.Stop();
        await _accepting;
    }

    public async ValueTask DisposeAsync()
    {
        await CutAsync();
        _listener.Dispose();
        _cut.Dispose();
    }

    private async Task AcceptAsync()
    {
        var connections = new List<Task>();
        try
        {
            while (true)
            {
                connections.Add(ForwardAsync(await _listener.AcceptTcpClientAsync(_cut.Token)));
            }
        }
        catch (OperationCanceledException)
        {
            await Task.WhenAll(connections);
        }
    }

    private async Task ForwardAsync(TcpClient client)
    {
        using var service = client;
        using var database = new TcpClient();
        try
        {
            await database.ConnectAsync(_database.Host, _database.Port, _cut.Token);
            await Task.WhenAny(
                service.GetStream().CopyToAsync(database.GetStream(), _cut.Token),
                database.GetStream().CopyToAsync(service.GetStream(), _cut.Token));
        }
        catch (Exception exception) when (exception is OperationCanceledException or IOException or SocketException)
        {
            // Both sides close below.
        }
    }
}
