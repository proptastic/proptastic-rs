using System.Linq;
using Xunit;
using static Proptastic.Properties;

namespace Sort.Tests;

public class SortTests
{
    [Fact]
    public void KeepsSize() => ForAll(Lists(Integers())).Check(xs => Assert.Equal(xs.Count, xs.Order().Count()));

    [Fact]
    public void Reverses() => ForAll(Lists(Integers())).Check(xs => Assert.Equal(xs, xs.AsEnumerable().Reverse().ToList()));
}
