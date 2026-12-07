import Counter
import Proptastic

open Lean (Json)

-- snippet: lean-counter-main
/-- An operation as Java names it: `Op.INCREMENT` is `"INCREMENT"`. -/
def Op.ofJson? : Json → Except String Op
  | .str "INCREMENT" => .ok .increment
  | .str "RESET" => .ok .reset
  | other => .error s!"no operation {other.compress}"

/-- One try's operations in, the count after each out. -/
def answer (values : Array Json) : Except String Proptastic.Answer := do
  let ops ← ((← (values.getD 0 Json.null).getArr?).toList.mapM Op.ofJson?)
  let outcome := match ops.getLast? with
    | none => "untouched"
    | some .increment => "counting"
    | some .reset => "cleared"
  return ⟨outcome, Lean.toJson (counts ops)⟩

def main : IO Unit :=
  Proptastic.serve "Counter"
    [⟨"untouched", "no operations"⟩,
     ⟨"counting", "the last operation is an increment"⟩,
     ⟨"cleared", "the last operation is a reset"⟩]
    [``reset_clears]
    answer
-- end snippet
