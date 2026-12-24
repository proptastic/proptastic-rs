- **Big numbers shrink to the smallest that fails.** A `BigInt` or an `i128` that had to stay under
  1,000 often stopped at a number like `9223372036854774840`, as shrinking ran out of tries stepping
  down two at a time. It now ends at 1,000, whichever seed found it. A value found at an edge, such
  as the largest decimal, also shrinks sooner beside other large numbers. Such a failure's
  counterexample changes, and so does its id (decision 215).
