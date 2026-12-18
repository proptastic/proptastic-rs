import Foundation
import Proptastic
import Testing

/// A property whose check traps on most inputs, ending the test process (S10): it runs only when
/// `LEDGER_CRASH` is set, as the CLI's crash replay test sets it, `TEST_RUNNER_LEDGER_CRASH` under
/// xcodebuild.
@Suite(.enabled(if: ProcessInfo.processInfo.environment["LEDGER_CRASH"] != nil))
struct Days {
  @Test func namesEveryDay() async {
    let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    await forAll(integers().atLeast(0).atMost(1000))
      .check { day in #expect(!names[day].isEmpty) }
  }
}
