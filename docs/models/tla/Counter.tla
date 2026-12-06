---- MODULE Counter ----
\* The counter the "Follow a model" quickstart batches: what each step may do to the count.
\* snippet: counter-spec
EXTENDS Naturals

CONSTANT Max
VARIABLE i

Init == i = 0

Increment == i < Max /\ i' = i + 1

Reset == i' = 0

Next == Increment \/ Reset
\* end snippet
====
