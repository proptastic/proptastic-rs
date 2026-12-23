- **Failures shrink further where two things must change at once.** Numbers one apart, `(59, 60)`,
  reach `(10, 9)`; an index into a list drops with the element before it, `[0, 5, 0, 0, 0, 1]` to
  `[1, 0]`; an amount moves from one number to the next; and a tree's branches swap. The public
  [shrinking challenge](https://github.com/jlink/shrinking-challenge)'s eleven failures now each
  end at one answer, from every one of 300 seeds. Such a failure's counterexample changes, and so
  does its id (decisions 193 and 202).
