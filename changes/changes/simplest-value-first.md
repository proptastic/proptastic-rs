- **`fails for any` tries each draw's simplest value first.** A draw that fails only from some
  threshold up was named by `fails for any` though it mattered: five waits of 0 to 100 ms that must
  add up to less than 9 ms shrank to `[0, 0, 0, 0, 9]` and said `fails for any: waits`, as hardly a
  fresh five adds up to less. Each draw is now tried at its simplest value, five 0s here, before
  it's drawn afresh, so the waits mattered, and the failure prints `waits = [_, _, _, _, 9]`
  (decision 197). It costs one try more for each draw. A seed draws the same inputs and shrinks to
  the same counterexample as before, and its pin line is unchanged; only the `fails for any` fact,
  and the parts it no longer hides, can differ.
