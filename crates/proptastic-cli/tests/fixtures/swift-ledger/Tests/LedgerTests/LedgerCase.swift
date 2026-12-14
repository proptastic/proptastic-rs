import Ledger
import Proptastic
import XCTest

final class LedgerCase: PropertyTestCase {
  func testTotalOfOne() async {
    await forAll(integers(Int.self)).check { amount in XCTAssertEqual(total([amount]), amount) }
  }
}
