- **A coverage-guided search from a seed searches the same way wherever its memory falls.** It was
  guided by every branch the test binary reached, proptastic's own code compiled into it and core's
  checks of a pointer among them, and those branch on where the process's memory falls: a path or a
  setting of another length, or one more property in the manifest, sent the same seed another way.
  It is now guided only by the branches it counts, and core's checks of an address guide it no
  more. Where the test binary's symbols can't be read, as on Windows, every branch still guides it.
