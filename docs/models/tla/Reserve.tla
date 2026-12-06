-------------------------------- MODULE Reserve --------------------------------
\* version: 1
\* Reserve capacity first: deciding and reserving is one step. With leases,
\* a crashed order's reservation runs out and its capacity returns.
EXTENDS Desk

CONSTANT Leases

ASSUME Leases \in BOOLEAN

VARIABLE reserved

vars == <<position, status, reserved>>

Init == DeskInit /\ reserved = 0

\* snippet: design-reserve
Reserve(o) ==
  /\ status[o] = "new"
  /\ IF Fits(position + reserved)
       THEN /\ reserved' = reserved + Quantity
            /\ status' = [status EXCEPT ![o] = "approved"]
       ELSE /\ status' = [status EXCEPT ![o] = "rejected"]
            /\ UNCHANGED reserved
  /\ UNCHANGED position

Execute(o) ==
  /\ status[o] = "approved"
  /\ position' = position + Quantity
  /\ reserved' = reserved - Quantity
  /\ status' = [status EXCEPT ![o] = "done"]
\* end snippet

\* snippet: design-reserve-crash
\* Crash and Expire aren't code the desk runs: they're what the world
\* does to it. A worker can die holding a reservation, and time passes.
Crash(o) ==
  /\ Crashes
  /\ status[o] = "approved"
  /\ status' = [status EXCEPT ![o] = "crashed"]
  /\ UNCHANGED <<position, reserved>>

Expire(o) ==
  /\ Leases
  /\ status[o] = "crashed"
  /\ reserved' = reserved - Quantity
  /\ status' = [status EXCEPT ![o] = "expired"]
  /\ UNCHANGED position
\* end snippet

Next == \E o \in Orders : Reserve(o) \/ Execute(o) \/ Crash(o) \/ Expire(o)

FairSpec == Init /\ [][Next]_vars /\ WF_vars(Next)

\* snippet: design-reserve-properties
\* What's reserved is what approved orders still hold.
NoLostCapacity ==
  reserved = Quantity * Cardinality({o \in Orders : status[o] = "approved"})

\* In the end, nothing stays reserved for an order that won't execute.
EventuallyReleased == <>[]NoLostCapacity

\* With leases, a crashed order holds its share until the lease runs out.
Accounted ==
  LET holding == {o \in Orders : status[o] \in {"approved", "crashed"}}
  IN  reserved = Quantity * Cardinality(holding)
\* end snippet

\* No order's lease has run out: a run that breaks it shows one that does.
NoneExpired == \A o \in Orders : status[o] # "expired"

==============================================================================
