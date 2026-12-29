using System.ComponentModel.DataAnnotations;
using System.Reflection;

using Orders.Api.Contracts;
using Orders.Api.Errors;

using Xunit;

namespace Orders.UnitTests.Contracts;

/// <summary>Rules for every request DTO, so that a new one cannot miss them.</summary>
public sealed class ContractConventionTests
{
    public static TheoryData<string, string> RequestProperties()
    {
        var data = new TheoryData<string, string>();
        foreach (var property in Requests().SelectMany(type => type.GetProperties()))
        {
            data.Add(property.DeclaringType!.Name, property.Name);
        }

        return data;
    }

    [Theory]
    [MemberData(nameof(RequestProperties))]
    public void ValidationMessage_StartsWithASharedCode(string type, string property)
    {
        var attributes = Requests().Single(candidate => candidate.Name == type)
            .GetProperty(property)!.GetCustomAttributes<ValidationAttribute>();

        Assert.All(attributes, attribute =>
            Assert.NotNull(FieldErrors.TryParse(property, attribute.ErrorMessage ?? string.Empty)));
    }

    [Theory]
    [MemberData(nameof(RequestProperties))]
    public void MandatoryProperty_IsNullable_SoThatValidationNamesIt(string type, string property)
    {
        var info = Requests().Single(candidate => candidate.Name == type).GetProperty(property)!;

        Assert.Equal(NullabilityState.Nullable, new NullabilityInfoContext().Create(info).WriteState);
    }

    private static IEnumerable<Type> Requests()
        => typeof(CreateOrderRequest).Assembly.GetTypes().Where(type =>
            type.Namespace == typeof(CreateOrderRequest).Namespace
            && type.Name.EndsWith("Request", StringComparison.Ordinal));
}
