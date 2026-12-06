//! The same code as `java/sample`: a small list library and a two-account
//! bank, checked only by proptastic properties (`tests/`). mutastic's hook
//! is tried on it.

pub mod bank;
pub mod lists;

pub use bank::Bank;
pub use lists::{reversed, sorted};
