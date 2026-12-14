- **`run` runs a Swift package's properties on SwiftPM.** A package whose `Package.swift` depends on
  proptastic's Swift library is run with `swift test`: every test on a first run, which registers
  the properties, then each property chosen by `--filter` and its id as an anchored regex, as the
  Swift edition's rerun line writes it. Any other Swift build still waits for its edition.
