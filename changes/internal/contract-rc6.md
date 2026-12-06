- **The contract is pinned at proptastic 4f8dedd, RC6.** It brings decision 122, Rust catching up
  with its library, and registers Rust's own names as differences: R13's `proptastic::sync`, R24's
  `Source` and `Choice`, R25's `Property`, `Run` and `CheckResult`, R27's `url_safe` and
  `unpadded` and R28's `domains_under`, `emails_at` and `urls_at`, so the library's ledger no
  longer lists them as its own. R13 names `try_lock`, so `proptastic::sync::Mutex` has it again,
  std's off a schedule and a point on one, as `RwLock`'s `try_read` and `try_write` are.
