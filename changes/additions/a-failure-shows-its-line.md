- **A failure shows the line it failed on.** `assert_eq!` says `left` and `right`, not what they
  were, so a failure said what was compared but not what was asserted. A failure now leads with
  the line of your test the check panicked on, read from its source, then the panic's own
  message: `↳ assert_eq!(sort(&xs).len(), xs.len())   sort.rs:19`. A statement over several lines
  reads as one, and one too wide for the output is cut with `…`. A panic in another crate's code
  or the standard library's adds nothing, and nor does a file that can't be read (decision 191).
