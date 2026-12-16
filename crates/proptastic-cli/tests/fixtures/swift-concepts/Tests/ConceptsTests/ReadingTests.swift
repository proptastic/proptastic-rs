import Proptastic
import Testing

@Suite struct ReadingTests {
  @Test func aBasketCostsUnderAThousand() async {
    let prices = integers().atLeast(0).atMost(500)
    await forAll(lists(prices).map(Basket.init)).check { basket in
      #expect(basket.total < 1_000)
    }
  }
}

/// A class of the page's own, which proptastic can't write as Swift.
final class Basket: CustomStringConvertible {
  let prices: [Int]

  init(_ prices: [Int]) { self.prices = prices }

  var total: Int { prices.reduce(0, +) }

  var description: String { "Basket \(prices)" }
}
