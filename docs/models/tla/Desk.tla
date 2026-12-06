------------------------------- MODULE Desk -------------------------------
\* version: 1
\* What every design of the trading desk shares: the orders and the
\* numbers, each order's status and the desk's position, and what must hold.
EXTENDS Naturals, FiniteSets

CONSTANTS Orders, Quantity, Start, Limit, Crashes

ASSUME Crashes \in BOOLEAN

VARIABLES position, status

\* snippet: desk-base
\* The desk starts at Start, every order new.
DeskInit == /\ position = Start
            /\ status = [o \in Orders |-> "new"]

\* An order fits beside what's held, p, if p + Quantity stays in the limit.
Fits(p) == p + Quantity <= Limit

\* The position never passes the limit.
Within == position <= Limit

\* In the end, every order is done or rejected.
EventuallyDecided ==
  <>(\A o \in Orders : status[o] \in {"done", "rejected"})

\* In the end, every order is settled; a crashed one counts.
EventuallySettled ==
  <>(\A o \in Orders :
       status[o] \in {"done", "rejected", "crashed", "expired"})
\* end snippet

\* Not every order is settled: a run that breaks it is one where all are.
Unsettled ==
  ~(\A o \in Orders :
      status[o] \in {"done", "rejected", "crashed", "expired"})
===========================================================================
