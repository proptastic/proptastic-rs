import Foundation
import Synchronization

/// The file `CODEC_TRACE` names, opened once, when there is one.
private let trace = Mutex<FileHandle?>(
  ProcessInfo.processInfo.environment["CODEC_TRACE"].flatMap { path in
    FileManager.default.createFile(atPath: path, contents: nil)
    return FileHandle(forWritingAtPath: path)
  })

/// Writes `bytes` to the trace, one hex line, when there is one: a module apart from the one
/// searched, so a search's coverage never counts it.
public func traced(_ bytes: [UInt8]) {
  let digits = Array("0123456789abcdef".utf8)
  var line: [UInt8] = []
  line.reserveCapacity(bytes.count * 2 + 1)
  for byte in bytes {
    line.append(digits[Int(byte >> 4)])
    line.append(digits[Int(byte & 0xF)])
  }
  line.append(UInt8(ascii: "\n"))
  trace.withLock { file in file?.write(Data(line)) }
}
