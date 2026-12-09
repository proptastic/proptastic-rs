//! The code the pattern pages test, each with the bug its page's property finds.

use std::collections::HashMap;

/// Amounts of money as people write them: 12.34 for 1234 cents.
pub mod money {
    // snippet: money
    pub fn format(cents: u32) -> String {
        format!("{}.{}", cents / 100, cents % 100)
    }

    pub fn parse(text: &str) -> Option<u32> {
        let (whole, fraction) = text.split_once('.')?;
        let fraction = format!("{fraction:0<2}");
        Some(whole.parse::<u32>().ok()? * 100 + fraction.parse::<u32>().ok()?)
    }
    // end snippet
}

pub mod stamps {
    use jiff::civil::{Date, Time};

    // snippet: stamps
    /// A time to the minute, written with the 12-hour clock's hour where
    /// the 24-hour clock's was meant.
    pub fn time(time: Time) -> String {
        format!("{:02}:{:02}", time.hour() % 12, time.minute())
    }

    pub fn read_time(text: &str) -> Option<Time> {
        Time::strptime("%H:%M", text).ok()
    }

    /// A date, written with the ISO week's year where the calendar's was meant.
    pub fn date(date: Date) -> String {
        date.strftime("%G-%m-%d").to_string()
    }

    pub fn read_date(text: &str) -> Option<Date> {
        Date::strptime("%Y-%m-%d", text).ok()
    }
    // end snippet
}

/// Tasks in a queue, the most urgent first, and the people they're for.
pub mod tasks {
    use std::cmp::Ordering;
    use std::hash::{Hash, Hasher};

    // snippet: by-priority
    /// Lower priorities first: the difference says which is smaller.
    pub fn by_priority(one: &i32, other: &i32) -> Ordering {
        one.wrapping_sub(*other).cmp(&0)
    }
    // end snippet

    // snippet: identifier
    /// An identifier of ASCII letters, digits, `_` and `-`, the same whatever
    /// its letters' case.
    #[derive(Debug, proptastic::SourceForm)]
    pub struct Identifier(pub String);

    impl PartialEq for Identifier {
        fn eq(&self, other: &Self) -> bool {
            self.0.eq_ignore_ascii_case(&other.0)
        }
    }

    impl Eq for Identifier {}

    impl Hash for Identifier {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.0.hash(state);
        }
    }
    // end snippet
}

/// Quantities typed into an order form.
pub mod quantities {
    // snippet: quantity-parse
    /// The quantity typed, or none if it isn't a whole number.
    pub fn parse(text: &str) -> Option<i32> {
        text.trim().parse().ok()
    }
    // end snippet
}

/// Orders, each discounted once.
pub mod orders {
    use std::cell::RefCell;
    use std::collections::HashSet;

    thread_local! {
        static DISCOUNTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    }

    // snippet: discounted
    /// An order's total, a tenth off the first time it's priced: the
    /// orders discounted kept in a cache that outlives each call.
    pub fn priced(order: &str, total: u32) -> u32 {
        let first = DISCOUNTED.with(|seen| {
            let mut seen = seen.borrow_mut();
            seen.insert(order.to_string())
        });
        if first { total - total / 10 } else { total }
    }
    // end snippet
}

// snippet: tidy
/// The name without spaces at either end, and one space between words.
pub fn tidy(name: &str) -> String {
    name.trim().replace("  ", " ")
}
// end snippet

/// Songs queued to play next, at most five.
#[derive(Debug, Default)]
pub struct Playlist {
    songs: Vec<String>,
}

pub const LIMIT: usize = 5;

impl Playlist {
    pub fn new() -> Self {
        Self::default()
    }

    // snippet: playlist
    pub fn add(&mut self, song: &str) {
        if self.songs.len() <= LIMIT {
            self.songs.push(song.to_string());
        }
    }

    pub fn remove(&mut self, song: &str) {
        if let Some(at) = self.songs.iter().position(|queued| queued == song) {
            self.songs.remove(at);
        }
    }

    pub fn len(&self) -> usize {
        self.songs.len()
    }
    // end snippet

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }
}

// snippet: playlist-change
/// One thing a listener does to the playlist.
#[derive(Debug, Clone, proptastic::SourceForm)]
pub enum PlaylistChange {
    Add(String),
    Remove(String),
}

impl PlaylistChange {
    pub fn apply_to(&self, playlist: &mut Playlist) {
        match self {
            PlaylistChange::Add(song) => playlist.add(song),
            PlaylistChange::Remove(song) => playlist.remove(song),
        }
    }
}
// end snippet

// snippet: combine
/// Fruit by name, with how many of each.
pub type Basket = HashMap<String, u32>;

/// Everything in both baskets.
pub fn combine(mine: &Basket, yours: &Basket) -> Basket {
    let mut all = HashMap::new();
    for basket in [mine, yours] {
        all.extend(basket.iter().map(|(fruit, n)| (fruit.clone(), *n)));
    }
    all
}
// end snippet

// snippet: split
/// Each person's share of the bill, in cents.
pub fn split(total_in_cents: u64, people: usize) -> Vec<u64> {
    vec![total_in_cents / people as u64; people]
}
// end snippet

// snippet: shipping
pub fn cost_in_cents(weight_in_grams: u32) -> u32 {
    if weight_in_grams <= 1_000 {
        return 400;
    }
    if weight_in_grams <= 5_000 {
        return 900;
    }
    400 + 50 * (weight_in_grams / 1_000)
}
// end snippet

// snippet: binary-search
/// Whether `sorted` holds `target`, halving the range it looks in each
/// time.
pub fn contains(sorted: &[u32], target: u32) -> bool {
    let mut low = 0_i64;
    let mut high = sorted.len() as i64 - 1;
    while low < high {
        let middle = (low + high) / 2;
        let value = sorted[middle as usize];
        if value == target {
            return true;
        }
        if value < target {
            low = middle + 1;
        } else {
            high = middle - 1;
        }
    }
    false
}
// end snippet
