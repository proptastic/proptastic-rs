- **`proptastic example` adds the `using static` a C# typed pin needs.** A step builder's pin,
  `.Example(Write([0, 0]))`, calls methods of the generated `<Name>Step` class, and the pin went in
  without the `using static` its failure's note names, so it didn't compile and was taken out
  again. The using now goes in with the pin, after the file's last `using`, else above its
  `namespace`, marked `// proptastic: <id>`, unless the file or the project's global usings have
  it; `--remove` takes the usings it marked out with the file's last pin.
- **A C# pin of steps on threads goes after `.Threads(…)`.** An example of steps on threads is
  `Thread(…)`s, which only the chain after `.Threads(n)` takes, and the pin went in after the
  `ForAll(…)` line, before it, where it didn't compile. It now goes after the line with
  `.Threads(…)`, as Rust's does, and a chain kept on one line is broken after it.
- **A pin that doesn't compile says the build's errors.** It quoted the build's last lines, where a
  project's analyzer warnings could bury the error that mattered; the compiler's errors are now
  kept before other lines, and said alone, each once.
