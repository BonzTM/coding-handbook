using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Options;

using Npgsql;

namespace Orders.Infrastructure.Data;

/// <summary>
/// Requires TLS with verification of the server outside Development and Test
/// (platform/operations.md, Data). The default mode of Npgsql is Prefer, which
/// falls back to plaintext without an error.
/// </summary>
internal sealed class DatabaseOptionsValidator(IHostEnvironment environment) : IValidateOptions<DatabaseOptions>
{
    public ValidateOptionsResult Validate(string? name, DatabaseOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (environment.IsDevelopment() || environment.IsEnvironment("Test") || string.IsNullOrEmpty(options.Default))
        {
            return ValidateOptionsResult.Success; // [Required] reports an empty value.
        }

        return new NpgsqlConnectionStringBuilder(options.Default).SslMode == SslMode.VerifyFull
            ? ValidateOptionsResult.Success
            : ValidateOptionsResult.Fail(
                "ConnectionStrings:Default needs SSL Mode=VerifyFull outside Development and Test.");
    }
}
