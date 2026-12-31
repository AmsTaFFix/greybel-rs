using GreyHackUtil.Extraction;

namespace GreyHackUtil.Tests;

public class SenderTests
{
    [Theory]
    [InlineData("GetActiveUser", "activeUser")]
    [InlineData("GetPID", "pid")]
    [InlineData("GetIPAddress", "ipAddress")]
    [InlineData("GetRuta", "ruta")]
    public void ShouldNameAValueAfterTheGetterItCameFrom(string getter, string expectedName)
    {
        string name = SenderReader.GetGetterName(getter);

        Assert.Equal(expectedName, name);
    }

    [Theory]
    [InlineData("GetPID", true)]
    [InlineData("Getaway", false)]
    [InlineData("Get", false)]
    public void ShouldTakeOnlyGettersForGetters(string method, bool expectedGetter)
    {
        bool getter = SenderReader.IsGetter(method);

        Assert.Equal(expectedGetter, getter);
    }

    [Theory]
    [InlineData("System.Int32", "int")]
    [InlineData("System.Byte[]", "bytes")]
    public void ShouldNameAValueWithoutANameAfterItsFieldType(string fieldType, string expectedName)
    {
        string name = SenderReader.GetStem(fieldType);

        Assert.Equal(expectedName, name);
    }
}
