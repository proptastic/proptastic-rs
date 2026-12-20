- **docs.rs links running examples of following a model.** `.follows(model, answer)`, `command`
  and `lean` link an integration test each that follows a model as a project of yours would: a
  model in any language, a binary of the package's, and a Lean model Lake built. A model starts a
  process, which a doctest doesn't, so these run as tests, in CI, Lean's where Lean is installed.
