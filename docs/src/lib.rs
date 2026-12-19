//! The code proptastic's docs test, which their properties check: each page's properties are under
//! `tests/`, and what they print under `output/` (`tests/export.rs` says how the site gets them).
//! `bill`, `calendar` and `shared_account` are proptastic.io's examples, tested in `tests/` by their names.
#![expect(
    clippy::missing_panics_doc,
    reason = "the pages' own code, published nowhere: a reader copies it from the page, where \
              a `# Panics` section would be noise"
)]
#![expect(
    missing_docs,
    reason = "the pages' own code, shown as a reader would write it, and published nowhere: a doc \
              comment on each item would be on every page that shows it"
)]

pub mod bank;
pub mod bill;
pub mod business_calendar;
pub mod calendar;
pub mod cells;
pub mod certificates;
pub mod cheatsheet;
pub mod checkout;
pub mod counter;
pub mod deadlock;
pub mod desk;
pub mod header;
pub mod inherited;
pub mod money;
pub mod paging;
pub mod patterns;
pub mod races;
pub mod reservation;
pub mod settlement;
pub mod shared_account;
pub mod stateful;
pub mod stock;
pub mod trading;
