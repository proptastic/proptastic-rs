// swift-tools-version: 6.2
// The seeds page's basket in Swift, as proptastic-swift's docs package has it: a property that
// fails from the seed 0x5eed on its first try, whose rerun line `proptastic run` makes its own.
// `tests/e2e/swift.rs` runs it with the real `swift`, and holds `docs/run.md` to what it printed.
// On proptastic's Swift library pinned at one commit.
import PackageDescription

let package = Package(
  name: "concepts",
  platforms: [.macOS(.v15)],
  dependencies: [
    .package(
      url: "https://github.com/proptastic/proptastic-swift.git",
      revision: "4260b541e8d1f1b84f4746255b7b2c7b613de828")
  ],
  targets: [
    .testTarget(
      name: "ConceptsTests",
      dependencies: [.product(name: "Proptastic", package: "proptastic-swift")]
    )
  ]
)
