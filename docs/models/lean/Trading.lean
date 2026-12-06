/-!
# The trading desk's calculation

TLC chose a design, reserve capacity first with leases, and showed it
keeps the limit as long as one decision is right: whether an order fits
beside what the position and the reservations already hold. These
theorems say that decision is right for every number, not just the ones
TLC tried. Core Lean only: no library to download.
-/

-- snippet: walkthrough-lean-fits
/-- An order of `quantity` fits when what's held, plus it, stays within
`limit`. -/
def canExecute (held quantity limit : Nat) : Bool :=
  held + quantity ≤ limit

/-- What a reservation does: approved, with what's reserved after it,
or rejected. -/
inductive Outcome where
  | approved (reserved : Nat)
  | rejected
  deriving Repr, DecidableEq

/-- The desk's decision for one order: does it fit beside the position
and every reservation? -/
def reserve (position reserved quantity limit : Nat) : Outcome :=
  if canExecute (position + reserved) quantity limit then
    .approved (reserved + quantity)
  else .rejected
-- end snippet

-- snippet: walkthrough-lean-keeps-within
/-- An approved order keeps the position and the reservations within the
limit. Each `show` states the goal at that point, and Lean checks it. -/
theorem reserve_keeps_within (position reserved quantity limit after : Nat)
    (approved : reserve position reserved quantity limit = .approved after) :
    position + after ≤ limit := by
  unfold reserve canExecute at approved
  split at approved
  · -- the order fit: `approved` says `after` is the new reservations
    rename_i fits
    show position + after ≤ limit
    cases approved
    show position + (reserved + quantity) ≤ limit
    simp at fits
    omega
  · -- the order didn't fit: `.rejected = .approved after` is impossible
    cases approved
-- end snippet

-- snippet: walkthrough-lean-rejects
/-- A rejected order is one that wouldn't fit: the desk refuses only what
would breach. -/
theorem reserve_rejects_only_breaches (position reserved quantity limit : Nat)
    (rejected : reserve position reserved quantity limit = .rejected) :
    limit < position + reserved + quantity := by
  grind [reserve, canExecute]
-- end snippet

-- snippet: walkthrough-lean-position
/-- The position after `trades`, recalculated in full: the start plus
their sum. -/
def fullPosition (start : Nat) (trades : List Nat) : Nat :=
  start + trades.sum

/-- The position after `trades`, kept as the desk keeps it: each trade
added as it comes. -/
def incrementalPosition (start : Nat) (trades : List Nat) : Nat :=
  trades.foldl (· + ·) start

/-- Keeping the position as trades come gives what a full recalculation
gives. -/
theorem incremental_is_full (start : Nat) (trades : List Nat) :
    incrementalPosition start trades = fullPosition start trades := by
  induction trades generalizing start <;>
    simp_all [incrementalPosition, fullPosition] <;> omega

/-- The position doesn't depend on the order trades arrive in: core Lean
knows a permutation keeps a sum (`List.Perm.sum_nat`). -/
theorem order_independent (start : Nat) {trades other : List Nat}
    (same : trades.Perm other) :
    fullPosition start trades = fullPosition start other := by
  simp [fullPosition, same.sum_nat]
-- end snippet
