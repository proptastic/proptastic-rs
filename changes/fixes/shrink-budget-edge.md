- **Shrinking never runs a check past its budget.** The pass that tries an unusual character as
  an `a` tried it two ways in one step, so a shrink whose budget ran out between them ran one
  check more than its budget allowed.
