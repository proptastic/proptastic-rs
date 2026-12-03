- **`proptastic run` runs each Gradle property under the task that ran it, by its project's real
  path.** A first run asks Gradle for the build's projects and runs every test task, so a property
  under `docsTest` is registered and later run there; a project whose directory isn't its path,
  `project(":app").projectDir = file("applications/app")`, is run as `:app`. Gradle older than 7.6
  runs with `--rerun-tasks`, as it has no `--rerun`. A property whose saved counterexample failed
  again no longer reads as the build overriding `--seed`.
