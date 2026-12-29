namespace Orders.Core;

/// <summary>
/// Another service did not answer in time, or is down. A client in Infrastructure
/// throws it. The transport maps it to 503.
/// </summary>
public sealed class DependencyUnavailableException(string dependency, Exception innerException)
    : Exception($"The dependency {dependency} does not answer.", innerException)
{
    public string Dependency { get; } = dependency;
}
