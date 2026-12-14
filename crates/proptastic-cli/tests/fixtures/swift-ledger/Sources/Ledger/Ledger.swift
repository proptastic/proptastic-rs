/// The sum of `amounts`.
public func total(_ amounts: [Int]) -> Int {
  amounts.reduce(0, &+)
}

/// `amount` split into `parts`, the rest dropped: wrong when `parts` is more than `amount`.
public func share(_ amount: Int, _ parts: Int) -> Int {
  amount / max(parts, 1)
}
