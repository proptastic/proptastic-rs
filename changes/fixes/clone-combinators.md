- **A domain made with `map`, `filter`, `flat_map`, `edges`, `written_as`, `domain(…)` or a tuple
  can be cloned.** proptastic's own domains could, but the ones made from them couldn't, so a
  helper returning `impl Domain<T> + Clone` didn't compile, and drawing one domain twice, as
  `for_all((versions(), versions()))` does, meant building it twice. Each is `Clone` when what it's
  made of is.
