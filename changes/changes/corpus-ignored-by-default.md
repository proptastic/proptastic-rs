- **The generated `.gitignore` leaves the corpus out.** `.proptastic/.gitignore` now lists
  `corpus/` beside `fuzz/`: the corpus is a cache, so a new project doesn't commit it by accident,
  and machines each grow their own. A team that wants git as the corpus's channel removes the
  line; `proposals.yaml` stays where git sees it.