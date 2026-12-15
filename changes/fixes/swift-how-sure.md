- **`explain` says how sure a Swift pass is.** The Swift edition's events didn't say, and `explain`
  read that as a run with no random tries. The Swift library now writes `howSure` on a pass, and
  `explain` prints the same `how sure:` line and long form for it as for Java and Rust.
