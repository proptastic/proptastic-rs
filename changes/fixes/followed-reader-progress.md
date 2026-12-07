- **Following a TLA+ spec can no longer run out of memory reading it.** The reader that splits a
  spec into tokens took each token's length on trust, and one of no characters would have kept it
  in place, adding the same token until memory ran out. It now stops there with an error naming
  the byte it couldn't read past.
