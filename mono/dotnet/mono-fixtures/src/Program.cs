using MonoFixtures.Fixtures;
using MonoFixtures.Output;

CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;

IFixtureBuilder[] builders =
[
    new NumberFixtureBuilder(),
    new CaseTableBuilder(),
    new StringFixtureBuilder(),
    new CollationFixtureBuilder(),
    new DictionaryFixtureBuilder(),
];
foreach (IFixtureBuilder builder in builders)
{
    builder.Write(new Crate(builder.CrateName));
}
