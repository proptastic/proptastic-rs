import Ledger
import Proptastic
import Testing

@Suite struct Balances {
  @Test func keepsTheTotal() async {
    await forAll(lists(integers(Int.self)))
      .check { amounts in #expect(total(amounts) == amounts.reduce(0, &+)) }
  }

  @Test func sharesAreFair() async {
    await forAll(integers().atLeast(0).atMost(100), integers().atLeast(1).atMost(10))
      .example(10, 2)
      .check { amount, parts in #expect(share(amount, parts) * parts == amount) }
  }
}
