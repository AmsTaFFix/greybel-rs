using GreyHackUtil.Assets;

namespace GreyHackUtil.Tests;

public class TextMeshFontExtractorTest
{
    [Theory]
    [InlineData("NotoSansMonoCJKsc-Regular SDF_ZH_01", false)]
    [InlineData("NotoSansMonoCJKsc-Regular SDF_ZH_02", true)]
    [InlineData("NotoSansMonoCJKsc-Regular SDF_ZH_11", true)]
    [InlineData("Mplus1Code-Regular SDF_JP", false)]
    public void ShouldSkipCjkFontsExceptTheFirst(string name, bool skip)
    {
        Assert.Equal(skip, TextMeshFontExtractor.SkipFont(name));
    }

    [Fact]
    public void ShouldCompactCharacterRanges()
    {
        uint[] characters = [81, 65, 67, 66, 80, 66];

        string json = TextMeshFontExtractor.ToCharacterRanges(characters).ToJsonString();

        Assert.Equal("[[65,67],[80,81]]", json);
    }
}
