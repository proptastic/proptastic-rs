- **A failure names its draws.** `#[proptastic::property]` beside `#[test]` reads the check
  closure's pattern as the test is compiled, `|sku|` or `|(sku, quantity)|`, and `.named("sku")`
  gives a domain's draw a label, which wins over the attribute's name and which `.edges`,
  `.excluding` and `.written_as` keep. The counterexample line
  reads `sku = "AAA-0000"`, `fails for any` and the sizes table name the draw, the event carries
  the name, and the pin line names each of several values in a block comment,
  `.example((/* sku */ "AAA-0000".to_string(), /* quantity */ 0_u32))`. Names change nothing
  else: the same calls run, with the same ids, streams and choices. A label is refused if it's
  empty, holds `*/` or `/*`, or breaks a line.
