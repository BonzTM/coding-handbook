using System.Reflection;

using Grpc.Core.Interceptors;

using Orders.Grpc.Api.Grpc.Interceptors;

using Xunit;

namespace Orders.Grpc.UnitTests.Grpc;

/// <summary>
/// The base <see cref="Interceptor"/> passes a call through when the subclass
/// does not override its call type. This test lists the call types from the
/// base class, so it fails for a missing override and for a call type that a
/// later gRPC release adds.
/// </summary>
public sealed class InterceptorCoverageTests
{
    public static TheoryData<Type, string> InterceptorsAndCallTypes()
    {
        var data = new TheoryData<Type, string>();
        var interceptors = typeof(ExceptionMappingInterceptor).Assembly.GetTypes()
            .Where(type => type.IsSubclassOf(typeof(Interceptor)));
        foreach (var interceptor in interceptors)
        {
            foreach (var handler in ServerHandlers(typeof(Interceptor)))
            {
                data.Add(interceptor, handler.Name);
            }
        }

        return data;
    }

    [Theory]
    [MemberData(nameof(InterceptorsAndCallTypes))]
    public void EveryInterceptor_OverridesEveryServerCallType(Type interceptor, string callType)
    {
        ArgumentNullException.ThrowIfNull(interceptor);

        var handler = Assert.Single(ServerHandlers(interceptor), method => method.Name == callType);

        Assert.Equal(interceptor, handler.DeclaringType);
    }

    private static IEnumerable<MethodInfo> ServerHandlers(Type type)
        => type.GetMethods().Where(method => method.Name.EndsWith("ServerHandler", StringComparison.Ordinal));
}
