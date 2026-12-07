- **The whole mutation runs are nightly and by hand, and the long ones run in shares.**
  `proptastic`'s needed about three hours and `proptastic-cli`'s more than one, and each was cut at
  the hour a job may take on every push to main. Each now runs in shares side by side, 8 and 6,
  and one more job puts them together as the whole run, held to the same baseline and floor. A
  push to main no longer starts one.
