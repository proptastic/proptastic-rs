- **A long list shrinks to the fewest items, in order.** A failure of many items could run out of
  its 2,000 runs part way: a basket that must reach 15,000 of prices up to 1,000 ended at 35 items
  in no order. It now shrinks to fifteen 1,000s, and twenty different numbers to 0 to 19. A size
  picked by `flat_map` shrinks with the list it sizes, and what's left of a sum goes in one item,
  `[500, 1000]`. *Counterexamples change:* the same seed draws the same tries, but may shrink to a
  simpler input than it did.
