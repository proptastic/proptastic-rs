# Explaining a property

A run says whether each property passed. What it knew to get there is spread across files: how
many tries ran and how sure that makes a pass, the outcomes of the model a property followed, the
counterexample it saved, the inputs kept in its corpus, the proposals waiting for a person.
`proptastic explain` puts all of it on one card, from the last run. It runs the property only when
there's no last run of it, and it exits 0 whatever it finds: it explains, it doesn't judge.

Each output below was captured from a real run of a calendar (Gradle) whose leap-year rule follows
a model, whose month lengths are classified, and whose November has 31 days. `tests/e2e/explain.rs`
holds the command to it, replaying the files that run left.

## Every property

```sh
proptastic explain
```

<!-- output: list -->
```text
 ✓ CalendarTest#everyMonthHasAtLeast28Days  passed 100 tries · calendar/CalendarTest.java:19
 ✓ CalendarTest#followsTheLeapYearRule      passed 100 tries · followed Calendar.isLeap · calendar/CalendarTest.java:13
 ✗ CalendarTest#novemberHas30Days           failed · counterexample c890c8808 · calendar/CalendarTest.java:29

 Next: proptastic explain 'CalendarTest#everyMonthHasAtLeast28Days'
```

## A property

The card's headline names the property, then where its `forAll` is. The facts follow, aligned on
their colons: the last run, how sure it makes a pass in full (the long form the library prints
under `PROPTASTIC_EXPLAIN`, worked from the event's numbers), the model and how often each outcome
came up, the counterexample saved, the corpus and the proposals. About says what the CLI knows it
by.

```sh
proptastic explain followsTheLeapYearRule
```

<!-- output: pass -->
```text
  ✓ PASSED  CalendarTest#followsTheLeapYearRule
    ┌─ src/test/java/calendar/CalendarTest.java:13
    │
 13 │     forAll(integers().atLeast(1).atMost(3_000))
    │

        last run: passed 100 tries · seed 0x3a78b1c526b4abf0 · local profile · 17ms
         started: 2026-12-03T07:02:19.397Z
        how sure: 0 of 100 tries failed, so under 3% of inputs drawn this way fail it (95% confidence)
    the tries: 100, drawn at random, and none failed. Examples and corpus
      entries were chosen, not drawn, so they aren't counted.
    the bound: if 2.95% of inputs drawn this way failed, all 100 tries would
      pass only 5% of the time, and less often if more failed. So, at 95%
      confidence, under 2.95% fail, shown rounded up as 3%. That's
      1 - 0.05^(1/100), about 3/100: the rule of three.
    drawn this way: from this property's domains, which draw small values and
      each domain's edges most often. The bound says nothing of inputs they
      never draw, nor of how often real use meets any input.
    edge cases: a value outside the domains, or one they seldom draw, may never
      have been tried: widen them, or add it with .edges(…) or .example(…).
    shrinking: only runs after a failure, so it has no part in a pass.
           model: Calendar.isLeap (command)
        outcomes: leap 21 (21%) · common 79 (79%)
  counterexample: none saved
          corpus: 2 inputs kept, 1 stale
       proposals: none

 Next: proptastic explain 'CalendarTest#followsTheLeapYearRule' leap

 About this property ───────────────────────────────────────────
          id: calendar.CalendarTest#followsTheLeapYearRule(), as the manifest names it
     domains: integers[1,3000]
  corpus key: calendar.CalendarTest#followsTheLeapYearRule(), the directory its inputs are kept in
  runs under: test, in the build's root
```

## One of its model's outcomes

```sh
proptastic explain followsTheLeapYearRule leap
```

<!-- output: outcome -->
```text
  OUTCOME  leap of Calendar.isLeap
    ┌─ src/test/java/calendar/CalendarTest.java:13
    │
 13 │     forAll(integers().atLeast(1).atMost(3_000))
    │

  property: CalendarTest#followsTheLeapYearRule
     model: Calendar.isLeap, no version (command)
     place: outcome 1 of 2: leap, common
     means: a leap year: a multiple of 4, not of 100 unless of 400
  last run: 21 of 100 tries (21%)
  smallest: 4
```

## A failure

```sh
proptastic explain novemberHas30Days
```

<!-- output: failure -->
```text
  ✗ FAILED  CalendarTest#novemberHas30Days
    ┌─ src/test/java/calendar/CalendarTest.java:29
    │
 29 │     forAll(integers().atLeast(1).atMost(3_000))
    │

        last run: failed · counterexample c890c8808 · on its saved counterexample · seed 0x1cf4306b152e2fe5
         started: 2026-12-03T07:02:19.420Z
           input: year = 1
          pin it: .example(1)
      check said: November has 30 days ==> expected: <true> but was: <false>
           rerun: proptastic run --only='calendar.CalendarTest#novemberHas30Days()' --seed=0x1cf4306b152e2fe5
  counterexample: c890c8808 saved in build/proptastic/counterexamples/calendar.CalendarTest_novemberHas30Days__-873013e2.txt, replayed first next run
          corpus: no inputs kept
       proposals: c890c8808: November has 30 days in every year

 Next: proptastic example c890c8808 · proptastic example c890c8808 --propose --reason="<why>"

 About this property ───────────────────────────────────────────
          id: calendar.CalendarTest#novemberHas30Days(), as the manifest names it
     domains: integers[1,3000]
  corpus key: calendar.CalendarTest#novemberHas30Days(), the directory its inputs are kept in
  runs under: test, in the build's root
```
