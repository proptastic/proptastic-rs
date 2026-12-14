- **The `slow` warning names the work that's slow.** Drawing is seldom slow for its sizes: it's
  usually costly work in a `map`, `filter` or `flat_map`, such as hashing a password, which each
  try and each shrink candidate pays again. The warning said only to bound the sizes. It's now laid
  out as `nondeterministic`'s, with the seed and the rerun line, and says to look for that work
  first: do it once, outside the domain, or in the check. Bounding the sizes comes second.
