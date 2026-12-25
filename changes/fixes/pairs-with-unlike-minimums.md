- **Two numbers that start at different minimums shrink to the smallest pair.** One from 1 and one
  from 0 that overflow when added could stop at two huge numbers, as shrinking only moved an amount
  between numbers with the same range. It now also does where both have the same type and the same
  maximum and neither goes below 0. Such a failure's counterexample changes, and so does its id
  (decision 216).
