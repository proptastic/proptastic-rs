- **`--only` takes an F# test's name with its spaces.** Its id writes each space with a `_`,
  `Codec.Tests.HeaderTests#any_bytes_read_as_a_header_or_none`, and `--only`, `--skip` and
  `explain` took only that spelling of the id, though a failure names the test as it's written.
  They now take a C# property's id, or any of its names, with spaces or with the id's `_` for
  each: `Codec.Tests.HeaderTests#any bytes read as a header or none` too. A name as it's written
  still wins over another property's spelled the id's way, and one that two properties' names
  are, so spelled, asks for an id.
