//! The guide on writes that fail: a watchlist saved in place, which a failed save empties, and a
//! payment that went through and reported that it hadn't.

mod support;

use std::collections::BTreeMap;
use std::io;

use proptastic::{booleans, elements, for_all, lists, require};
use support::Failing;

// snippet: failing-disk
/// What the watchlist needs of a disk. Any call can fail.
trait Disk {
    fn create(&mut self, file: &str) -> io::Result<()>;
    fn append(&mut self, file: &str, line: &str) -> io::Result<()>;
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    fn lines(&self, file: &str) -> Vec<String>;
}
// end snippet

// snippet: failing-save-in-place
/// Saves the watchlist, a symbol a line.
fn save(disk: &mut impl Disk, symbols: &[String]) -> io::Result<()> {
    disk.create("watchlist")?;
    for symbol in symbols {
        disk.append("watchlist", symbol)?;
    }
    Ok(())
}
// end snippet

// snippet: failing-fake-disk
/// A disk in memory, one of whose calls fails.
#[derive(Default)]
struct FlakyDisk {
    files: BTreeMap<String, Vec<String>>,
    left: Option<u32>,
}

impl FlakyDisk {
    /// Lets `calls` work, then fails one.
    fn fail_after(&mut self, calls: u32) {
        self.left = Some(calls);
    }

    fn call(&mut self) -> io::Result<()> {
        let failing = self.left == Some(0);
        self.left = self.left.and_then(|left| left.checked_sub(1));
        if failing {
            return Err(io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }
}

impl Disk for FlakyDisk {
    fn create(&mut self, file: &str) -> io::Result<()> {
        self.call()?;
        self.files.insert(file.into(), Vec::new());
        Ok(())
    }

    fn append(&mut self, file: &str, line: &str) -> io::Result<()> {
        self.call()?;
        let lines = self.files.entry(file.into()).or_default();
        lines.push(line.into());
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.call()?;
        let lines = self.files.remove(from).unwrap_or_default();
        self.files.insert(to.into(), lines);
        Ok(())
    }

    fn lines(&self, file: &str) -> Vec<String> {
        self.files.get(file).cloned().unwrap_or_default()
    }
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: failing-property
#[test]
#[proptastic::property]
fn a_failed_save_keeps_the_old_list() {
    let symbols = ["AAPL", "MSFT", "NVDA"].map(String::from);
    let watchlists = lists(elements(symbols));
    let drawn = (watchlists.clone(), watchlists, 0..=9_u32);
    for_all(drawn).check(|(old, updated, worked)| {
        let mut disk = FlakyDisk::default();
        save(&mut disk, &old).unwrap();

        disk.fail_after(worked);
        let failed = save(&mut disk, &updated).is_err();

        let kept = if failed { old } else { updated };
        assert_eq!(disk.lines("watchlist"), kept);
    });
}
// end snippet

// snippet: failing-save-beside
/// Saves beside the watchlist, then puts the whole of it in place.
fn save_whole(disk: &mut impl Disk, symbols: &[String]) -> io::Result<()> {
    disk.create("watchlist.new")?;
    for symbol in symbols {
        disk.append("watchlist.new", symbol)?;
    }
    disk.rename("watchlist.new", "watchlist")
}
// end snippet

// snippet: failing-whole-property
#[test]
#[proptastic::property]
fn a_failed_save_of_the_whole_keeps_the_old_list() {
    let symbols = ["AAPL", "MSFT", "NVDA"].map(String::from);
    let watchlists = lists(elements(symbols));
    let drawn = (watchlists.clone(), watchlists, 0..=9_u32);
    for_all(drawn).check(|(old, updated, worked)| {
        let mut disk = FlakyDisk::default();
        save_whole(&mut disk, &old).unwrap();

        disk.fail_after(worked);
        let failed = save_whole(&mut disk, &updated).is_err();

        require(25, failed, "the save failed");
        let kept = if failed { old } else { updated };
        assert_eq!(disk.lines("watchlist"), kept);
    });
}
// end snippet

/// How many times a payment is tried.
const TRIES: u32 = 3;

// snippet: failing-pay-again
/// Pays the order, trying again when the call fails.
fn pay(bank: &mut Bank, order: &str, cents: u64) -> io::Result<()> {
    for tries in 1..TRIES {
        if bank.charge(&format!("{order}/{tries}"), cents).is_ok() {
            return Ok(());
        }
    }
    bank.charge(&format!("{order}/{TRIES}"), cents)
}
// end snippet

// snippet: failing-fake-bank
/// A bank whose first calls fail, before the charge or after it.
struct Bank {
    fails: u32,
    charged: bool,
    charges: BTreeMap<String, u64>,
}

impl Bank {
    fn new(fails: u32, charged: bool) -> Self {
        let charges = BTreeMap::new();
        Self {
            fails,
            charged,
            charges,
        }
    }

    /// Charges once for each key, however often it's asked.
    fn charge(&mut self, key: &str, cents: u64) -> io::Result<()> {
        let failing = self.fails > 0;
        if !failing || self.charged {
            self.charges.insert(key.into(), cents);
        }
        if failing {
            self.fails -= 1;
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }

    fn total(&self) -> u64 {
        self.charges.values().sum()
    }
}
// end snippet

#[ignore = "fails on purpose: its page shows the failure"]
// snippet: failing-charged-once
#[test]
#[proptastic::property]
fn an_order_is_charged_once() {
    let drawn = (1..=100_000_u64, 0..=2_u32, booleans());
    for_all(drawn).check(|(cents, fails, charged)| {
        let mut bank = Bank::new(fails, charged);
        pay(&mut bank, "order-1", cents).unwrap();
        assert_eq!(bank.total(), cents);
    });
}
// end snippet

// snippet: failing-pay-once
/// Pays the order under one key, so the bank knows a retry.
fn pay_once(bank: &mut Bank, order: &str, cents: u64) -> io::Result<()> {
    for _ in 1..TRIES {
        if bank.charge(order, cents).is_ok() {
            return Ok(());
        }
    }
    bank.charge(order, cents)
}
// end snippet

#[test]
#[proptastic::property]
fn an_order_paid_under_one_key_is_charged_once() {
    let drawn = (1..=100_000_u64, 0..=2_u32, booleans());
    for_all(drawn).check(|(cents, fails, charged)| {
        let mut bank = Bank::new(fails, charged);
        pay_once(&mut bank, "order-1", cents).unwrap();
        assert_eq!(bank.total(), cents);
    });
}

#[test]
fn the_failures_are_the_pages() {
    support::failures(
        "failing",
        &[
            Failing {
                name: "in-place",
                test: "a_failed_save_keeps_the_old_list",
                seed: "0x5eed",
                under: &[],
            },
            Failing {
                name: "charged-twice",
                test: "an_order_is_charged_once",
                seed: "0x5eed",
                under: &[],
            },
        ],
    );
}
