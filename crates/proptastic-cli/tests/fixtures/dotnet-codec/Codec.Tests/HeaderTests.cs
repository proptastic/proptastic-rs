using Xunit;
using static Proptastic.Properties;

namespace Codec.Tests;

/// <summary>
/// The fuzzing page's properties: any bytes read as a header or as none, the magic checked in a
/// loop, as signed bytes, and as one <c>uint</c>. Each writes the inputs it's given to the trace.
/// </summary>
public class HeaderTests
{
    [Fact]
    public void AnyBytesReadAsAHeaderOrNone() =>
        ForAll(Bytes().OfSize(atLeast: 6, atMost: 12)).Check(bytes =>
        {
            Trace.Traced(bytes);
            _ = HeaderReader.Read(bytes);
        });

    [Fact]
    public void AnyBytesSizeABlockSignedOrNone() =>
        ForAll(Bytes().OfSize(atLeast: 6, atMost: 12)).Check(bytes =>
        {
            Trace.Traced(bytes);
            _ = HeaderReader.BlockSizeSigned(bytes);
        });

    [Fact]
    public void AnyBytesSizeABlockWholeOrNone() =>
        ForAll(Bytes().OfSize(atLeast: 6, atMost: 12)).Check(bytes =>
        {
            Trace.Traced(bytes);
            _ = HeaderReader.BlockSizeWhole(bytes);
        });
}
