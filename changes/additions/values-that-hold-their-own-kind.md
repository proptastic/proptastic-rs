- **`recursive(…)` draws values that hold others like them,** such as JSON, folders and expressions.
  Give it a domain for the leaves and a closure that makes a value from its branches:
  `recursive(numbers, |inner| domain_of((inner.clone(), inner), add))`. Every draw ends, and stays
  small. Where a branch depends on where it is, tell it: `recursive_from(height, |left, inner| …)`
  draws each branch from `inner(left - 1)`, so a balanced tree comes out balanced. A failure shrinks
  further than the same tree drawn by hand: its shape can change, a level lower or a branch in place
  of another, and the rest of the tree stays as it was (decision 207).
