//! The choice sequence. Every domain draws bounded whole numbers from a
//! [`Source`], and the source records each one with its bound. Replaying
//! the values reproduces the input; shrinking edits the values, not the
//! input, so every domain shrinks for free.

use crate::{Domain, IntoDomain};

/// SplitMix64: small, fast, good enough for a spike, and trivially ported.
#[derive(Clone, Debug)]
pub(crate) struct SplitMix64(u64);

impl SplitMix64 {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, max]`. Modulo bias is irrelevant at spike quality.
    fn up_to(&mut self, max: u64) -> u64 {
        match max.checked_add(1) {
            Some(n) => self.next_u64() % n,
            None => self.next_u64(),
        }
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// One recorded choice: the value handed out and the bound it was drawn
/// under. The bound says what the number meant, so a replayed value above
/// it is clamped, and the shrinker never proposes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: u64,
    pub max: u64,
}

/// Upper bound on choices per try: past it every draw answers 0, which
/// ends collections and keeps a runaway domain finite.
pub const MAX_CHOICES: usize = 8 * 1024;

enum Origin {
    Random(SplitMix64),
    Replay(Vec<u64>),
    Bytes(Vec<u8>, usize),
}

/// A choice sequence: random, replayed from values, or read from bytes.
/// It is also the handle a named custom domain receives:
/// `domain(|d| Trade { quantity: d.draw(1..=1_000_000), … })`.
pub struct Source {
    origin: Origin,
    record: Vec<Choice>,
}

impl Source {
    /// Fresh choices from a seeded generator, biased towards the edges.
    pub fn random(seed: u64) -> Self {
        Self::from(Origin::Random(SplitMix64::new(seed)))
    }

    /// Replays recorded values; past their end every choice is 0.
    pub fn replay(values: &[u64]) -> Self {
        Self::from(Origin::Replay(values.to_vec()))
    }

    /// Reads choices from raw bytes, as a fuzzer hands them out: as many
    /// big-endian bytes as each bound needs, wrapped into the bound. When
    /// the bytes run out every choice is 0.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::from(Origin::Bytes(bytes.to_vec(), 0))
    }

    fn from(origin: Origin) -> Self {
        Self {
            origin,
            record: Vec::new(),
        }
    }

    /// Draws one value from a domain: `d.draw(1..=100)`, `d.draw(&account)`.
    pub fn draw<T>(&mut self, domain: impl IntoDomain<T>) -> T {
        domain.into_domain().draw(self)
    }

    /// The choices handed out so far, each with its bound.
    pub fn choices(&self) -> &[Choice] {
        &self.record
    }

    pub(crate) fn into_choices(self) -> Vec<Choice> {
        self.record
    }

    /// One choice in `[0, max]`. Zero is always the simplest answer.
    pub fn choice(&mut self, max: u64) -> u64 {
        self.next(max, None)
    }

    /// A coin that comes up true with probability `p` when random. It is
    /// recorded as a choice in `[0, 1]`, so shrinking pushes it to false.
    pub fn weighted(&mut self, p: f64) -> bool {
        self.next(1, Some(p)) == 1
    }

    fn next(&mut self, max: u64, p: Option<f64>) -> u64 {
        let value = if self.record.len() >= MAX_CHOICES {
            0
        } else {
            match &mut self.origin {
                Origin::Random(rng) => match p {
                    Some(p) => u64::from(rng.unit() < p),
                    None => biased(rng, max),
                },
                Origin::Replay(values) => values.get(self.record.len()).map_or(0, |&v| v.min(max)),
                Origin::Bytes(bytes, at) => read_bytes(bytes, at, max),
            }
        };
        self.record.push(Choice { value, max });
        value
    }
}

fn read_bytes(bytes: &[u8], at: &mut usize, max: u64) -> u64 {
    let width = (64 - max.leading_zeros() as usize).div_ceil(8);
    let Some(chunk) = bytes.get(*at..*at + width) else {
        *at = bytes.len();
        return 0;
    };
    *at += width;
    let raw = chunk.iter().fold(0u64, |acc, &b| acc << 8 | u64::from(b));
    max.checked_add(1).map_or(raw, |n| raw % n)
}

/// Random draws favour the edges: zero, small values and the maximum turn
/// up far more often than uniform sampling would find them.
fn biased(rng: &mut SplitMix64, max: u64) -> u64 {
    match rng.next_u64() % 16 {
        0 => 0,
        1 => max,
        2 | 3 => rng.up_to(max.min(16)),
        4 => rng.up_to(max.min(255)),
        _ => rng.up_to(max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(source: &Source) -> Vec<u64> {
        source.choices().iter().map(|c| c.value).collect()
    }

    #[test]
    fn replay_reproduces_a_random_run() {
        let mut first = Source::random(42);
        let drawn: Vec<u64> = (0..20).map(|i| first.choice(i * 7)).collect();
        let mut again = Source::replay(&values(&first));
        let replayed: Vec<u64> = (0..20).map(|i| again.choice(i * 7)).collect();
        assert_eq!(drawn, replayed);
    }

    #[test]
    fn each_choice_keeps_its_bound() {
        let mut source = Source::random(7);
        source.choice(9);
        source.weighted(0.5);
        let bounds: Vec<u64> = source.choices().iter().map(|c| c.max).collect();
        assert_eq!(bounds, [9, 1]);
    }

    #[test]
    fn choices_stay_in_bounds() {
        let mut source = Source::random(7);
        for max in [0, 1, 2, 10, 1000, u64::MAX] {
            for _ in 0..200 {
                assert!(source.choice(max) <= max);
            }
        }
    }

    #[test]
    fn an_exhausted_replay_answers_zero() {
        let mut source = Source::replay(&[5]);
        assert_eq!(source.choice(9), 5);
        assert_eq!(source.choice(9), 0);
        assert_eq!(values(&source), [5, 0]);
    }

    #[test]
    fn an_out_of_bound_replay_clamps() {
        let mut source = Source::replay(&[13]);
        assert_eq!(source.choice(9), 9);
        assert_eq!(source.choices(), [Choice { value: 9, max: 9 }]);
    }

    #[test]
    fn bytes_are_read_as_wide_as_each_bound() {
        // A u8 choice takes one byte, a u16 choice two, a flag one.
        let mut source = Source::from_bytes(&[200, 1, 2, 7]);
        assert_eq!(source.choice(255), 200);
        assert_eq!(source.choice(u64::from(u16::MAX)), 0x0102);
        assert_eq!(source.choice(1), 1);
        assert_eq!(source.choice(255), 0);
    }

    #[test]
    fn weighted_records_one_or_zero() {
        let mut source = Source::random(1);
        for _ in 0..100 {
            source.weighted(0.5);
        }
        assert!(source.choices().iter().all(|c| c.value <= 1));
        assert!(values(&source).contains(&0));
        assert!(values(&source).contains(&1));
    }

    #[test]
    fn the_choice_budget_ends_in_zeros() {
        let mut source = Source::random(3);
        for _ in 0..MAX_CHOICES {
            source.choice(u64::MAX);
        }
        assert_eq!(source.choice(u64::MAX), 0);
    }
}
