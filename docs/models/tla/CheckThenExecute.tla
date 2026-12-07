--------------------------- MODULE CheckThenExecute ---------------------------
\* version: 1
\* Check an order against the position, and execute it later.
EXTENDS Desk

vars == <<position, status>>

Init == DeskInit

\* snippet: design-check-then-execute
Check(o) ==
  /\ status[o] = "new"
  /\ status' = [status EXCEPT ![o] =
                  IF Fits(position) THEN "approved" ELSE "rejected"]
  /\ UNCHANGED position

Execute(o) ==
  /\ status[o] = "approved"
  /\ position' = position + Quantity
  /\ status' = [status EXCEPT ![o] = "done"]

Next == \E o \in Orders : Check(o) \/ Execute(o)
\* end snippet

FairSpec == Init /\ [][Next]_vars /\ WF_vars(Next)

==============================================================================
