- **The corpus page says where a search's inputs are.** It said the corpus holds what a fuzz run
  kept, but a coverage-guided search keeps its inputs in `fuzz/kept/`, in proptastic's directory,
  and only the counterexamples a fuzz run's rounds find go into the corpus (decision 56).
