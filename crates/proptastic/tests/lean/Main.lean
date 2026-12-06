import Leap

/-!
The leap-year model as a program proptastic starts: it speaks proptastic's model protocol. Its
first line names the model, the cases it tells apart and the theorems `lake build` checked; then,
for each line in, one try's year, `[2024]`, it says which case that is and whether it's a leap
year.
-/

/-- The first line: the model's name, its cases and what it proved. -/
def hello : String :=
  "{\"model\":\"LeapYear\",\"outcomes\":[{\"name\":\"leap\"},{\"name\":\"common\"}]," ++
  "\"proved\":[\"leap_2000\",\"common_1900\"]}"

/-- One try's year in, `[2024]`, the model's case and answer out. -/
def answer (line : String) : String :=
  let digits := line.toList.filter Char.isDigit
  let year := digits.foldl (fun year digit => 10 * year + (digit.toNat - '0'.toNat)) 0
  if digits.isEmpty then "{\"error\":\"no year in the line\"}"
  else if isLeap year then "{\"outcome\":\"leap\",\"answer\":true}"
  else "{\"outcome\":\"common\",\"answer\":false}"

/-- Answers line after line until stdin closes: one process for every try. -/
partial def serve (stdin stdout : IO.FS.Stream) : IO Unit := do
  let line ← stdin.getLine
  if line.isEmpty then return
  stdout.putStrLn (answer line)
  stdout.flush
  serve stdin stdout

def main : IO Unit := do
  let stdout ← IO.getStdout
  stdout.putStrLn hello
  stdout.flush
  serve (← IO.getStdin) stdout
