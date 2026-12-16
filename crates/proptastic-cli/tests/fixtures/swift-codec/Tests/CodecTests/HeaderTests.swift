import Codec
import CodecTrace
import Proptastic
import Testing

/// The fuzzing page's properties: any bytes read as a header or as none, the magic checked in a
/// loop, as signed bytes, and as one `UInt32`. Each writes the inputs it's given to the trace.
@Suite struct HeaderTests {
  @Test func anyBytesReadAsAHeaderOrNone() async {
    await forAll(bytes().ofSize(6...12)).check { bytes in
      traced(bytes)
      _ = HeaderReader.read(bytes)
    }
  }

  @Test func anyBytesSizeABlockSignedOrNone() async {
    await forAll(bytes().ofSize(6...12)).check { bytes in
      traced(bytes)
      _ = HeaderReader.blockSizeSigned(bytes)
    }
  }

  @Test func anyBytesSizeABlockWholeOrNone() async {
    await forAll(bytes().ofSize(6...12)).check { bytes in
      traced(bytes)
      _ = HeaderReader.blockSizeWhole(bytes)
    }
  }
}
