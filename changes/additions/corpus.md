- **`proptastic corpus` shows, merges and prunes the inputs kept.** Bare, each property's entries
  and how many are stale, and the orphans, directories no property uses any more, each with its
  likely cause (`renamed tests? give them .id(…)`), never dropped unsaid. `--merge=DIR` copies in
  another corpus's entries, such as CI's, by name. `--prune` drops the orphans, keeps the stale
  entries that still decode under the domains as they are now (the library re-keys them) and
  drops the rest, keeps a minimal cover from mutastic's record in `PROPTASTIC_CORPUS_MATRIX` or
  says it needs one, and holds each property to 16 entries. It says `inputs kept`, never coverage.
