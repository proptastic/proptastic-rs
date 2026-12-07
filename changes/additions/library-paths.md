- **A Rust property draws path text with the names that broke real tools, behind the `paths`
  feature.** `proptastic::paths::paths()` draws one to five names joined by `/`, about one name in
  four a hostile one: `..`, `.git` in another case or with a code point HFS+ ignores, `git~1`,
  `CON` and `aux.txt`, trailing dots and spaces, an accent as NFC or NFD writes it, the other
  separator inside a name, and names past 255 characters; one try in 8, a path such as
  `.Git/config`. `paths_under(PathProfile::Posix)` and `paths_under(PathProfile::Windows)` draw
  one system's. Each is a `String`, never a `PathBuf`, and the same choices draw the same path as
  the Java edition's. A failure shrinks toward `a`. Provisional: a minor release may change what
  it draws.
