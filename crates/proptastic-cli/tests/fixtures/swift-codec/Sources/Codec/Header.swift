// A copy of proptastic-swift's docs/Sources/Header/Header.swift at cd47de6 (proptastic-swift#100),
// the reader the fuzzing page shows, so the code searched here is the code the page shows.
// The coverage-guided fuzzing page's header reader, with a bug only one shape of input reaches,
// and two other ways to write its check of the magic bytes.

// snippet: fuzzing-reader
/// A file's header: how many blocks it holds, and each one's size.
public struct Header: Equatable, Sendable {
  /// How many blocks the file holds.
  public let blocks: UInt8
  /// Each block's size.
  public let blockSize: UInt8
}

/// Reads a file's header: CA FE BA BE, a count of blocks, and their size.
public enum HeaderReader {
  /// The bytes every file starts with.
  static let magic: [UInt8] = [0xCA, 0xFE, 0xBA, 0xBE]

  /// The header `bytes` start with, or nil when they don't.
  public static func read(_ bytes: [UInt8]) -> Header? {
    guard bytes.count >= 6 else { return nil }
    for (at, byte) in magic.enumerated() where bytes[at] != byte {
      return nil
    }
    let blocks = bytes[4]
    let size = bytes[5]
    return Header(blocks: blocks, blockSize: size / blocks)
  }
}
// end snippet

extension HeaderReader {
  // snippet: fuzzing-signed
  /// The magic compared byte by byte as `Int8`s, signed, where 0xCA is
  /// -54.
  public static func blockSizeSigned(_ bytes: [UInt8]) -> UInt8? {
    guard bytes.count >= 6 else { return nil }
    let byte = { (at: Int) in Int8(bitPattern: bytes[at]) }
    guard byte(0) == -54, byte(1) == -2, byte(2) == -70, byte(3) == -66
    else { return nil }
    return bytes[5] / bytes[4]
  }
  // end snippet

  // snippet: fuzzing-whole
  /// The magic read as one `UInt32`, and compared at once.
  public static func blockSizeWhole(_ bytes: [UInt8]) -> UInt8? {
    guard bytes.count >= 6 else { return nil }
    let magic = bytes[0..<4].reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
    guard magic == 0xCAFE_BABE else { return nil }
    return bytes[5] / bytes[4]
  }
  // end snippet
}
