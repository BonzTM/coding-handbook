using System.Threading.Channels;

using Microsoft.Extensions.Options;
using Microsoft.IdentityModel.Protocols;
using Microsoft.IdentityModel.Protocols.OpenIdConnect;
using Microsoft.IdentityModel.Tokens;

namespace Orders.Grpc.Api.Auth;

/// <summary>
/// The signing keys of the identity provider (platform/security.md, User And
/// Service Tokens). One background loop fetches them. A request only reads the
/// cache, so a provider that hangs cannot stall requests.
///
/// The ConfigurationManager of the library is not enough: it keeps old keys
/// forever, it refreshes only when a request arrives, and after a failure each
/// request can start another fetch.
/// </summary>
internal sealed partial class SigningKeyCache(
    IHttpClientFactory clients,
    IOptions<AuthOptions> options,
    IHostEnvironment environment,
    TimeProvider time,
    ILogger<SigningKeyCache> logger)
    : BackgroundService, IConfigurationManager<OpenIdConnectConfiguration>
{
    public const string HttpClientName = "signing-keys";

    public static readonly TimeSpan RefreshInterval = TimeSpan.FromHours(1);
    public static readonly TimeSpan MaxAge = TimeSpan.FromHours(24);

    /// <summary>The shortest time between two fetches, also for unknown key IDs.</summary>
    public static readonly TimeSpan MinimumInterval = TimeSpan.FromMinutes(1);

    /// <summary>Before the first success, the service is not ready and tries more often.</summary>
    public static readonly TimeSpan StartupInterval = TimeSpan.FromSeconds(5);

    private static readonly TimeSpan _firstLoadWait = TimeSpan.FromSeconds(3);

    private readonly TaskCompletionSource _firstLoad = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private readonly Channel<bool> _requests = Channel.CreateBounded<bool>(
        new BoundedChannelOptions(1) { FullMode = BoundedChannelFullMode.DropWrite });

    private volatile Keys? _keys;

    /// <summary>False before the first fetch, and when the last success is too old.</summary>
    public bool IsUsable => _keys is { } keys && time.GetUtcNow() - keys.FetchedAt < MaxAge;

    public async Task<OpenIdConnectConfiguration> GetConfigurationAsync(CancellationToken cancel)
    {
        if (_keys is null)
        {
            await WaitForFirstLoadAsync(cancel).ConfigureAwait(false);
        }

        return IsUsable
            ? _keys!.Configuration
            : throw new SigningKeysUnavailableException("The signing keys are missing or older than 24 hours.");
    }

    /// <summary>The JwtBearer handler calls this for a token with an unknown key ID.</summary>
    public void RequestRefresh() => _requests.Writer.TryWrite(true);

    protected override async Task ExecuteAsync(CancellationToken stoppingToken)
    {
        while (true)
        {
            bool isFresh = await TryFetchAsync(stoppingToken).ConfigureAwait(false);
            await Task.Delay(_keys is null ? StartupInterval : MinimumInterval, time, stoppingToken)
                .ConfigureAwait(false);
            if (isFresh)
            {
                await WaitForRequestAsync(RefreshInterval - MinimumInterval, stoppingToken).ConfigureAwait(false);
            }
        }
    }

    private async Task<bool> TryFetchAsync(CancellationToken stoppingToken)
    {
        try
        {
            using var client = clients.CreateClient(HttpClientName);
            var documents = new DocumentRetriever(client, AuthOptionsValidator.IsRelaxed(environment));
            _keys = new Keys(await FetchAsync(documents, stoppingToken).ConfigureAwait(false), time.GetUtcNow());
            _firstLoad.TrySetResult();
            return true;
        }
        catch (Exception exception) when (!stoppingToken.IsCancellationRequested)
        {
            LogFetchFailed(exception);
            return false;
        }
    }

    private async Task<OpenIdConnectConfiguration> FetchAsync(
        DocumentRetriever documents, CancellationToken cancellationToken)
    {
        var auth = options.Value;
        if (string.IsNullOrEmpty(auth.JwksUrl))
        {
            string discovery = $"{auth.Authority.TrimEnd('/')}/.well-known/openid-configuration";
            return await OpenIdConnectConfigurationRetriever.GetAsync(discovery, documents, cancellationToken)
                .ConfigureAwait(false);
        }

        string json = await documents.GetDocumentAsync(auth.JwksUrl, cancellationToken).ConfigureAwait(false);
        var configuration = new OpenIdConnectConfiguration { Issuer = auth.Authority };
        foreach (var key in new JsonWebKeySet(json).GetSigningKeys())
        {
            configuration.SigningKeys.Add(key);
        }

        return configuration;
    }

    private async Task WaitForFirstLoadAsync(CancellationToken cancellationToken)
    {
        try
        {
            await _firstLoad.Task.WaitAsync(_firstLoadWait, time, cancellationToken).ConfigureAwait(false);
        }
        catch (TimeoutException exception)
        {
            throw new SigningKeysUnavailableException("The signing keys did not load.", exception);
        }
    }

    private async Task WaitForRequestAsync(TimeSpan longest, CancellationToken stoppingToken)
    {
        using var due = new CancellationTokenSource(longest, time);
        using var either = CancellationTokenSource.CreateLinkedTokenSource(due.Token, stoppingToken);
        try
        {
            await _requests.Reader.ReadAsync(either.Token).ConfigureAwait(false);
        }
        catch (OperationCanceledException) when (!stoppingToken.IsCancellationRequested)
        {
            // The interval is over.
        }
    }

    [LoggerMessage(Level = LogLevel.Warning, Message = "signing key refresh failed")]
    private partial void LogFetchFailed(Exception exception);

    /// <summary>The retriever of the library ignores the token, so a hanging provider would delay the stop.</summary>
    private sealed class DocumentRetriever(HttpClient client, bool allowsHttp) : IDocumentRetriever
    {
        public Task<string> GetDocumentAsync(string address, CancellationToken cancel)
            => allowsHttp || address.StartsWith("https://", StringComparison.OrdinalIgnoreCase)
                ? client.GetStringAsync(new Uri(address), cancel)
                : throw new InvalidOperationException($"The identity provider names '{address}'. Keys need https.");
    }

    private sealed record Keys(OpenIdConnectConfiguration Configuration, DateTimeOffset FetchedAt);
}

/// <summary>
/// The service cannot check any token. That is a failed dependency (503), not a
/// bad token (401), because a client would throw away its good token.
/// </summary>
#pragma warning disable CA1064 // Only this host throws and catches it.
internal sealed class SigningKeysUnavailableException(string message, Exception? inner = null)
    : Exception(message, inner);
#pragma warning restore CA1064
