/// A file's header: how many blocks it holds, and each one's size.
public struct Header: Equatable, Sendable {
  public let blocks: UInt32
  public let blockSize: UInt32
}

/// Reads a file's header: CA FE BA BE, a count of blocks, and their size.
public enum HeaderReader {
  /// The bytes every file starts with.
  static let magic: [UInt8] = [0xCA, 0xFE, 0xBA, 0xBE]

  /// The header `bytes` start with, or none when they don't.
  public static func read(_ bytes: [UInt8]) -> Header? {
    if bytes.count < 6 {
      return nil
    }
    for at in 0..<magic.count {
      if bytes[at] != magic[at] {
        return nil
      }
    }
    let blocks = UInt32(bytes[4])
    let size = UInt32(bytes[5])
    return Header(blocks: blocks, blockSize: size / blocks)
  }

  /// The magic compared byte by byte as `Int8`s, signed, where 0xCA is -54.
  public static func blockSizeSigned(_ bytes: [UInt8]) -> UInt8? {
    if bytes.count < 6 {
      return nil
    }
    let byte = { (at: Int) in Int8(bitPattern: bytes[at]) }
    if byte(0) != -54 || byte(1) != -2 || byte(2) != -70 || byte(3) != -66 {
      return nil
    }
    return bytes[5] / bytes[4]
  }

  /// The magic read as one `UInt32`, and compared at once.
  public static func blockSizeWhole(_ bytes: [UInt8]) -> UInt8? {
    if bytes.count < 6 {
      return nil
    }
    let magic = bytes[0..<4].reduce(UInt32(0)) { whole, byte in whole << 8 | UInt32(byte) }
    if magic != 0xCAFE_BABE {
      return nil
    }
    return bytes[5] / bytes[4]
  }
}
