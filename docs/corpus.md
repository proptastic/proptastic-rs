# The inputs kept

A property's corpus is the inputs worth trying first: each counterexample a run recorded, and each
one `proptastic fuzz` found, so a bug found at night fails the next run anywhere the corpus is
shared, until it's fixed. `.proptastic/corpus/` holds them, a directory a
property, an entry a file named by its choices' hash, so one input found on two machines is one
file. It's a cache: a fuzz run rebuilds it, so it isn't committed, and nothing here is coverage,
only inputs kept. The inputs a coverage-guided search keeps aren't here, as every run replays the
corpus: they're beside it in `.proptastic/fuzz/`, which the next search of the property starts
from, and `proptastic corpus` leaves alone.

`proptastic corpus` shows what's kept, merges in another machine's, such as CI's, and prunes it:
the directories no property uses any more, the entries a change of domains made stale, the
entries a minimal cover doesn't need, and anything past 16 a property.

Each output below was captured from a real run of the calendar sample (Gradle), and
`tests/e2e/corpus.rs` holds the command to it.

## What's kept

```sh
proptastic corpus
```

<!-- output: list -->
```text
 Inputs kept ───────────────────────────────────────────────────────────

  CalendarTest#everyMonthHasAtLeast28Days  none
  CalendarTest#followsTheLeapYearRule      none
  CalendarTest#novemberHas30Days           5 inputs · 2 stale

 ! 2 orphans, directories no property here uses
    calendar.CalendarTest#novemberHasThirtyDays()  1 input: renamed tests? give them .id(…)
    id.leap-years                                  1 input: an .id(…) changed, or its property is gone

  proptastic corpus --prune drops them; nothing does it unasked.

  Corpus  .proptastic/corpus
    Kept  5 inputs kept for 1 property · 2 stale · 2 orphans

the corpus is a cache; a fuzz run rebuilds it
```

A directory no property in the manifests uses is an orphan. It's never dropped unsaid: the list
names its likely cause. One keyed on a test's class and method means the test was renamed or moved,
and an `.id(…)` on the property keeps its corpus through that; one keyed on an id means the id
changed, or the property is gone.

## Merging another corpus

```sh
proptastic corpus --merge=ci-corpus
```

<!-- output: merge -->
```text
merged 3 new inputs from ci-corpus into 3 properties' corpora; 1 was kept already, by name.

the corpus is a cache; a fuzz run rebuilds it
```

`--only` and `--skip` choose whose inputs it copies, by name or by a quoted pattern
([Choosing properties](run.md#choosing-properties)): `--merge=ci-corpus --only='*Calendar*'` leaves
every other property's behind. They choose whose it shows and prunes too.

## Pruning

`--prune` drops the orphans; runs the properties with stale entries once, with
`PROPTASTIC_CORPUS_REKEY=true`, so the library re-keys those whose choices still decode the same
under the domains as they are now, and drops the rest; keeps a minimal cover, the fewest entries
that still catch every mutant any entry caught, from mutastic's record in
`PROPTASTIC_CORPUS_MATRIX`; and holds each property to 16 entries, the cover's first. The cover is
found by a search, not picked greedily: of the covers that size, it keeps the one whose entries'
names come first, so the same corpus always keeps the same entries. When no 16 entries catch every
mutant, the prune keeps 16 picked greedily, the entry that catches the most not yet caught first,
and names the mutants they miss; and a search that takes more than 1,000,000 steps stops, and the
prune says that property's cover may not be the fewest.

```sh
PROPTASTIC_CORPUS_MATRIX=matrix.tsv proptastic corpus --prune
```

<!-- output: prune -->
```text
dropped 2 orphans: calendar.CalendarTest#novemberHasThirtyDays() and id.leap-years.
of the stale entries, 1 still decodes and was re-keyed; 1 didn't, and was dropped.
the minimal cover from matrix.tsv keeps 1 input that catches every mutant any entry caught; 2 dropped.
each property holds at most 16; 0 past it dropped.

the corpus is a cache; a fuzz run rebuilds it. A prune has no undo.
```
