- **The Rust library draws strings a regular expression matches.**
  `strings().matching(r"[A-Z]{3}-\d{4}")` reads the `regex` crate's own syntax with `regex-syntax`,
  the parser that crate uses, and checks every draw with that crate. Each alternative is as likely
  as another, a repeat is its least and about 7 more, and each character is as likely as another
  its class holds, so a counterexample shrinks to the first alternative, the fewest repeats and the
  plainest characters: `"AAA-0000"`. `.` and other classes that hold most of Unicode lean as
  `strings()` does. A part that limits a match without drawing a character, such as a lookaround, a
  back reference, `\b`, a flag or a Unicode property, is refused when the domain is made, naming it.
