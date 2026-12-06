/-!
# Leap years

The rule the model answers with, and theorems `lake build` checks, so a model that builds is one
whose proofs hold.
-/

/-- A year is a leap year when 4 divides it, but not 100 unless 400 does. -/
def isLeap (year : Nat) : Bool :=
  year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)

theorem leap_2000 : isLeap 2000 = true := by decide

theorem common_1900 : isLeap 1900 = false := by decide
