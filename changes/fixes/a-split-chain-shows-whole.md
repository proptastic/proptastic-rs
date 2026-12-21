- **A chain split over lines shows from its start.** A failure in a chain of calls rustfmt splits
  over lines showed only the last call on the line it failed on, `↳ expect("overflow")`. It now
  shows the chain from its receiver, `↳ price.checked_add(fee).expect("overflow")`, and so does a
  chain on one line after a `let` or in a closure.
