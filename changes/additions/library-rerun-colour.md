- **A failing Rust property says how to run it again, in colour on a terminal, and fenced for an
  agent.** A `rerun:` line runs the one test that failed from its seed: `PROPTASTIC_SEED=0x… cargo
  test -p <package> --lib -- --exact <path>`, `--test <stem>` and the like by its test binary, or
  `cargo nextest run -E 'binary_id(…) & test(=…)'` under nextest, and `proptastic run --only='<id>'
  --seed=0x…` when the CLI runs it; health checks, coverage and a bad `PROPTASTIC_SEED` end in it
  too. A failure on the test's own terminal is coloured as mutastic's output is, and plain
  anywhere else, `PROPTASTIC_COLOR`, `NO_COLOR`, `FORCE_COLOR`, `CLICOLOR_FORCE` and
  `CARGO_TERM_COLOR=always` choosing; stripping the colour gives the plain text back.
  `PROPTASTIC_AGENT=1` leads a failure with its verdict and the rules for an agent and fences the
  rest as data, and `PROPTASTIC_LOG` appends a line for each property run.
