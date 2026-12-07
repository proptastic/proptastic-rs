/-!
# The counter's model

The counter `BatchedCounter` should be: an increment adds one, a reset clears it. Core Lean only.
-/

-- snippet: lean-counter
/-- What a test does to the counter. -/
inductive Op where
  | increment
  | reset

/-- One operation on the count. -/
def step (i : Nat) : Op → Nat
  | .increment => i + 1
  | .reset => 0

/-- The count after each operation, from zero. -/
def counts (ops : List Op) : List Nat :=
  (ops.scanl step 0).tail

/-- A reset clears the count, whatever came before it. -/
theorem reset_clears (ops : List Op) :
    (ops ++ [Op.reset]).foldl step 0 = 0 := by
  simp [List.foldl_append, step]
-- end snippet
