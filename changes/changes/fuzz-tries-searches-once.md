- **`fuzz --tries=N` without `--for` searches each property once, then ends.** It searched round
  after round until Ctrl-C, a fresh search every N tries. Now each search has no time limit but
  `--for`'s, so the count decides where it stops, and rounds of the build run once with that many
  tries. A worker of 1.1.0 or later is sent the tries and stops at exactly that many.
