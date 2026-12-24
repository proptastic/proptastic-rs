- **A test on threads can follow a model:** `.threads(2).follows(|| Box::new(Plain::new()))`, and
  on tasks, `.tasks(2).follows(…)` and `.follows_async(…).await`. Steps on threads were compared
  with the same steps taken one at a time on the code, so a step that's wrong on one thread as well
  passed. Give a plain version of the state, with no locks, and what each step recorded must also
  fit some order of the steps on it. Races are found and said as before, and a failure that only
  the model shows says it isn't one (decision 209).
