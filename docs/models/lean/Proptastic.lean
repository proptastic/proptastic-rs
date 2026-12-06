import Lean.Data.Json

/-!
# Proptastic's model protocol

A model is a program proptastic runs beside the code, talking in lines of JSON. `serve` speaks
it: its first line names the model, the outcomes it tells apart and the theorems `lake build`
checked; then, for each line in, one try's values, it writes the outcome and answer `answer`
gives, or the error it gives, which fails the property saying what the model said.
-/

namespace Proptastic

open Lean (Json)

/-- One of a model's outcomes: its name, and what it means. -/
structure Outcome where
  name : String
  about : String

/-- The model's answer to one try: which outcome it is, and what the code should answer. -/
structure Answer where
  outcome : String
  answer : Json

/-- The first line: the model's name, its outcomes and what it proved. -/
def hello (model : String) (outcomes : List Outcome) (proved : List Lean.Name) : Json :=
  Json.mkObj
    [("model", model),
     ("outcomes", Json.arr (outcomes.toArray.map fun outcome =>
        Json.mkObj [("name", outcome.name), ("about", outcome.about)])),
     ("proved", Json.arr (proved.toArray.map fun name => Json.str name.toString))]

/-- One line in, the answer's line out: `{"outcome", "answer"}`, or `{"error"}`. -/
def reply (answer : Array Json → Except String Answer) (line : String) : Json :=
  let given := do
    let values ← (← Json.parse line).getArr?
    answer values
  match given with
  | .ok said => Json.mkObj [("outcome", said.outcome), ("answer", said.answer)]
  | .error message => Json.mkObj [("error", Json.str message)]

/-- Answers line after line until stdin closes: one process for every try. -/
partial def answering (answer : Array Json → Except String Answer)
    (stdin stdout : IO.FS.Stream) : IO Unit := do
  let line ← stdin.getLine
  if line.isEmpty then return
  stdout.putStrLn (reply answer line).compress
  stdout.flush
  answering answer stdin stdout

/-- A model's `main`: says its name, outcomes and theorems, then answers each try's values. -/
def serve (model : String) (outcomes : List Outcome) (proved : List Lean.Name)
    (answer : Array Json → Except String Answer) : IO Unit := do
  let stdout ← IO.getStdout
  stdout.putStrLn (hello model outcomes proved).compress
  stdout.flush
  answering answer (← IO.getStdin) stdout

end Proptastic
