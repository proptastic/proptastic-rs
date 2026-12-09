- **`corpus --prune` keeps the fewest entries that catch every mutant, as it says.** It picked them
  greedily, so entries catching {1,2,3,4}, {1,2,5} and {3,4,6} kept all three where the last two
  do. A search now finds the fewest, the first in order on a tie. When no 16 entries catch every
  mutant it keeps 16 picked greedily and names the mutants they miss, and a search past 1,000,000
  steps says its cover may not be the fewest.
