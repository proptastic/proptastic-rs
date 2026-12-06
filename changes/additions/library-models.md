- **A Rust property follows a model.** `.follows(model, answer)` in place of `.check` runs each
  try's values past a model, `command(["python3", "model.py"])` or `lean("Trading")`, the program
  Lake built in `models/lean` (`PROPTASTIC_MODELS` moves it), and fails where the code's answer
  isn't the model's: `does not follow model <name> <version> (<kind>)`, then what each said,
  shrunk as any failure. Values and answers are serde's data model in proptastic's own JSON,
  whole numbers exact up to `i128` and `u128`, a set marked with `#[serde(with =
  "proptastic::json::set")]` or `proptastic::Set(…)`. A pass fails when an outcome never came up,
  with its seed, unless `.unreachable(outcome, reason)` says why; otherwise it says what it
  followed, with the model's version, each outcome's count and how sure it is, and its event
  records the model and its outcomes.
