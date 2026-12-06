---- MODULE BigCounter ----
\* The counter of Counter.tla, followed past what a graph holds: its config counts to a million.
EXTENDS Naturals

CONSTANT Max
VARIABLE i

Init == i = 0

Increment == i < Max /\ i' = i + 1

Reset == i' = 0

Next == Increment \/ Reset
====
