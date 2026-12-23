- **Failures in nested structures, such as a parser's terms, shrink further.** Deleting one part can
  leave a number after it off by one, such as a variable that counts the scopes around it. Shrinking
  now deletes the part and moves that number by one together, where each alone made the failure go
  away. Such a failure's counterexample changes, and so does its id (decision 204).
