// swift-tools-version: 6.2
// The CLI's Swift fixture: a property that passes and one that fails under Swift Testing, one under
// XCTest, on proptastic's Swift library pinned at one commit. `tests/e2e/swift.rs` runs it with the
// real `swift`; `tests/fixtures/swift-runs` holds what its runs wrote, which a stand-in replays.
import PackageDescription

let package = Package(
  name: "ledger",
  platforms: [.macOS(.v15)],
  products: [.library(name: "Ledger", targets: ["Ledger"])],
  dependencies: [
    .package(
      url: "https://github.com/proptastic/proptastic-swift.git",
      revision: "f8678f4bfdb0104d8caa3d5980f4082df71a19ae")
  ],
  targets: [
    .target(name: "Ledger"),
    .testTarget(
      name: "LedgerTests",
      dependencies: ["Ledger", .product(name: "Proptastic", package: "proptastic-swift")]
    ),
  ]
)
