import Trading
import Proptastic

/-!
The model of the desk's decision, as a program proptastic starts: `Proptastic.serve` speaks
proptastic's model protocol. Its first line names the model, the cases it tells apart and the
theorems `lake build` checked; then, for each line in, one try's reservation, it says which case
that is and whether the order is approved.
-/

open Lean (Json)

-- snippet: walkthrough-lean-model
/-- The cases the model tells apart, and what each means. -/
def outcomes : List Proptastic.Outcome :=
  [⟨"fits", "the order fits, with room to spare"⟩,
   ⟨"fills", "the order exactly fills the limit"⟩,
   ⟨"breach", "the order would take what's held past the limit"⟩]

/-- The theorems about `reserve`: a name that isn't a theorem here doesn't
compile. -/
def proved : List Lean.Name :=
  [``reserve_keeps_within, ``reserve_rejects_only_breaches]

/-- One reservation in, the model's case and answer out. -/
def answer (values : Array Json) : Except String Proptastic.Answer := do
  let order := values.getD 0 Json.null
  let position ← order.getObjValAs? Nat "position"
  let reserved ← order.getObjValAs? Nat "reserved"
  let quantity ← order.getObjValAs? Nat "quantity"
  let limit ← order.getObjValAs? Nat "limit"
  let outcome := match reserve position reserved quantity limit with
    | .approved _ =>
      if position + reserved + quantity = limit then "fills" else "fits"
    | .rejected => "breach"
  return ⟨outcome, Json.bool (outcome != "breach")⟩

def main : IO Unit :=
  Proptastic.serve "Trading.reserve" outcomes proved answer
-- end snippet
