- **A Swift binary that traps at once is still replayed and found.** fuzz and `run` took a
  running file marked `crashed` as this search's only when the file system stamped it at or after
  the search began, but Linux stamps files by a clock that moves a tick at a time, so a try that
  trapped within a few milliseconds of the start was missed and called the binary's failure. A
  running file stamped up to a second before the start now counts.
