// swift-tools-version: 6.2
// The fuzzing page's header reader in Swift, a package of its own, which `tests/e2e/searches.rs`
// searches from fixed seeds to write the page's Swift figures, on Linux, where fuzz searches a
// Swift package coverage-guided. Its properties write what they're given through `CodecTrace`, a
// module apart, so no search counts it. On proptastic's Swift library pinned at one commit.
import PackageDescription

let package = Package(
  name: "codec",
  platforms: [.macOS(.v15)],
  products: [.library(name: "Codec", targets: ["Codec"])],
  dependencies: [
    .package(
      url: "https://github.com/proptastic/proptastic-swift.git",
      revision: "7547b2756b69673076b25fd83efb392036402909")
  ],
  targets: [
    .target(name: "Codec"),
    .target(name: "CodecTrace"),
    .testTarget(
      name: "CodecTests",
      dependencies: [
        "Codec", "CodecTrace", .product(name: "Proptastic", package: "proptastic-swift"),
      ]
    ),
  ]
)
