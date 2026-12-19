# Changes for the next release

When every pull request adds its entry to the end of a CHANGELOG.md, any two that merge close
together conflict, and the merge queue drops one. So each entry is a file of its own here until a
release gathers them into CHANGELOG.md, as in mutastic-rs. The first release, its subject
`chore(release): version X.Y.Z`, creates CHANGELOG.md with a `## Unreleased` section above its own,
as mutastic-rs's has, before `scripts/changelog.sh release` writes into it.

## Adding an entry

A change someone using proptastic would notice gets an entry: a file
`changes/<section>/<slug>.md`, the slug a few words of your own in lower case with hyphens, such as
`changes/fixes/gradle-rerun.md`. The file is the entry as CHANGELOG.md will show it: a bullet with
its lead sentence in bold, then the paragraph, wrapped at 100 columns, each line after the first
indented two spaces.

```markdown
- **A Gradle build runs its tests again when only a setting changed.** Gradle called the test
  task up to date, so `--seed` reached no test. `run` now passes `--rerun`.
```

The sections, in the order a release lists them:

| Directory          | Heading          | For                                                        |
| ------------------ | ---------------- | ---------------------------------------------------------- |
| `breaking-changes` | Breaking changes | something that worked and now doesn't, for a major release |
| `security`         | Security         | a fix that keeps a project or a machine safe               |
| `additions`        | Additions        | something new                                              |
| `changes`          | Changes          | something that works differently                           |
| `fixes`            | Fixes            | something that was wrong                                   |
| `internal`         | Internal         | what only someone working on proptastic sees               |

`scripts/changelog.sh` is mutastic-rs's, copied as it is, so it also knows mutastic's sections for
cards and scores; proptastic doesn't use them. In a section, entries come in the order they
reached `main`. A section's `_intro.md`, if it has one, is a paragraph above its entries.

## Checking and releasing

```sh
scripts/changelog.sh check                     # each file is in a section and shaped as an entry
scripts/changelog.sh preview                   # the next release's section, as it would read
scripts/changelog.sh release X.Y.Z             # writes it into CHANGELOG.md, deletes the files
scripts/changelog.sh notes X.Y.Z               # release-notes/X.Y.Z.md, for its GitHub release
sh scripts/test-changelog.sh                   # tests notes and check --for
```

CHANGELOG.md is the full record. A release's GitHub notes aren't its section but a few highlights
written for it, `release-notes/X.Y.Z.md` ([RELEASING.md](../RELEASING.md#release-notes)).

CI runs `check` on every pull request, which holds those notes to their rules too, and fails one
that edits CHANGELOG.md unless it's a release, its subject `chore(release): version X.Y.Z`.
