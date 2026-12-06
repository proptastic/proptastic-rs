//! The choice sequence a try draws from. Every domain asks its [`Source`] for choices, unsigned
//! whole numbers up to a bound, and for nothing else: so the choices replay a try exactly, a
//! shrinker can work on the numbers without knowing the domains, and the files keep one text for
//! any input (`counterexamples.choices` in the contract).
//!
//! A choice of 0 is always the simplest value a domain draws: a list's end, a number's 0.

use proptastic_files::choices::{Choice, Choices};

use crate::{Domain, IntoDomain};

/// Where a try's choices come from.
enum Origin {
    /// Drawn afresh, leaning to small values and the largest, where bugs live.
    Random(SplitMix64),
    /// Read back from choices a try drew, each clamped to the bound it's drawn under now, then 0.
    Replay { choices: Vec<Choice>, next: usize },
}

/// The choices one try draws, each kept with its bound. It is also the handle a domain draws
/// with: `source.draw(&digits)`.
pub struct Source {
    origin: Origin,
    drawn: Vec<Choice>,
}

impl Source {
    /// Fresh choices from `seed`: the same seed draws the same choices.
    pub fn random(seed: u64) -> Self {
        Self::from(Origin::Random(SplitMix64(seed)))
    }

    /// Choices read back from `choices`, as a saved counterexample or a corpus entry replays them.
    /// A value past the bound it's drawn under now is clamped to that bound, and every choice past
    /// the last is 0, so choices from older domains still draw an input.
    pub fn replay(choices: &Choices) -> Self {
        Self::from(Origin::Replay {
            choices: choices.choices().to_vec(),
            next: 0,
        })
    }

    fn from(origin: Origin) -> Self {
        Self {
            origin,
            drawn: Vec::new(),
        }
    }

    /// One value from `domain`, or from a range or a tuple of domains: what a domain made of
    /// others calls to draw each part, `source.draw(&names)` or `source.draw(1..=100)`.
    pub fn draw<T>(&mut self, domain: impl IntoDomain<T>) -> T {
        domain.into_domain().draw(self)
    }

    /// A choice in `0..=bound`. Drawn at random it is the bound one time in 16; else up to 3, up
    /// to 255, or any, each a third of the rest.
    pub fn choice(&mut self, bound: u64) -> u64 {
        let value = match &mut self.origin {
            Origin::Random(random) => leaning(random, bound),
            Origin::Replay { choices, next } => replayed(choices, next, bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound` that, drawn at random, is as likely to be any one as another: for
    /// picking among equals, where leaning to small ones would weigh the first more. It is kept as
    /// any choice is, so it replays and shrinks the same way.
    pub fn even(&mut self, bound: u64) -> u64 {
        let value = match &mut self.origin {
            Origin::Random(random) => random.up_to(bound),
            Origin::Replay { choices, next } => replayed(choices, next, bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound` drawn as [`even`](Self::even) draws one, but at random one of
    /// `likely`, each at most `bound`, with chance `p`: a range's ends, where bugs live.
    pub(crate) fn even_or(&mut self, bound: u64, likely: &[u64], p: f64) -> u64 {
        let value = match &mut self.origin {
            Origin::Random(random) => {
                if random.unit() < p {
                    likely[random.up_to(likely.len() as u64 - 1) as usize]
                } else {
                    random.up_to(bound)
                }
            }
            Origin::Replay { choices, next } => replayed(choices, next, bound),
        };
        self.record(value, bound)
    }

    /// A choice in `0..=bound`, `bound` as wide as it needs, kept as 64-bit choices, the most
    /// significant first (decision 87). Each choice's bound is `bound`'s own 64 bits at that place
    /// while every choice before it equals `bound`'s, else 2^64-1, so the choices' order is the
    /// index's. At random the index is drawn whole, leaning as [`choice`](Self::choice) leans, and
    /// is `near`, at most `bound`, with chance `p`.
    pub(crate) fn wide(&mut self, bound: u128, near: Option<u128>, p: f64) -> u128 {
        let count = if bound >> 64 == 0 { 1 } else { 2 };
        // The limbs drawn, the most significant first, each clamped to its bound below.
        let mut limbs = [0_u64; 2];
        match &mut self.origin {
            Origin::Random(random) => {
                let drawn = wide_at_random(random, bound, near, p);
                limbs = [(drawn >> 64) as u64, drawn as u64];
            }
            Origin::Replay { choices, next } => {
                for limb in &mut limbs[2 - count..] {
                    *limb = replayed(choices, next, u64::MAX);
                }
            }
        }
        let mut index = 0_u128;
        let mut on_bound = true;
        for (place, limb) in limbs[2 - count..].iter().enumerate() {
            let most = (bound >> (64 * (count - 1 - place))) as u64;
            let limb_bound = if on_bound { most } else { u64::MAX };
            let limb = self.record((*limb).min(limb_bound), limb_bound);
            on_bound &= limb == most;
            index = (index << 64) + u128::from(limb);
        }
        index
    }

    /// A choice of 0 or 1, kept as `1/1` or `0/1`: drawn at random, true with chance `p`.
    pub fn flag(&mut self, p: f64) -> bool {
        let value = match &mut self.origin {
            Origin::Random(random) => u64::from(random.unit() < p),
            Origin::Replay { choices, next } => replayed(choices, next, 1),
        };
        self.record(value, 1) == 1
    }

    /// The choices drawn so far, in order, each with the bound it was drawn under.
    pub fn choices(&self) -> Choices {
        Choices::from(self.drawn.clone())
    }

    fn record(&mut self, value: u64, bound: u64) -> u64 {
        self.drawn.push(Choice { value, bound });
        value
    }
}

/// The next replayed value, clamped to `bound`; 0 once the choices run out.
fn replayed(choices: &[Choice], next: &mut usize, bound: u64) -> u64 {
    let value = choices
        .get(*next)
        .map_or(0, |choice| choice.value.min(bound));
    *next += 1;
    value
}

/// The bound one time in 16; else uniform up to 3, 255 or the bound, each a third of the rest.
fn leaning(random: &mut SplitMix64, bound: u64) -> u64 {
    let bucket = random.next() % 16;
    if bucket == 0 {
        return bound;
    }
    let most = match bucket % 3 {
        0 => 3,
        1 => 255,
        _ => u64::MAX,
    };
    random.up_to(most.min(bound))
}

/// A wide index at random: `near` with chance `p`, else as [`leaning`] draws a single choice.
fn wide_at_random(random: &mut SplitMix64, bound: u128, near: Option<u128>, p: f64) -> u128 {
    if let Some(near) = near {
        if random.unit() < p {
            return near;
        }
    }
    let bucket = random.next() % 16;
    if bucket == 0 {
        return bound;
    }
    let most = match bucket % 3 {
        0 => 3,
        1 => 255,
        _ => u128::MAX,
    };
    random.wide_up_to(most.min(bound))
}

/// SplitMix64: each value the next of a 64-bit counter's walk, its bits spread by [`mixed`].
pub(crate) struct SplitMix64(pub(crate) u64);

impl SplitMix64 {
    const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(Self::GAMMA);
        mixed(self.0)
    }

    /// Uniform in `0..=bound`, without the bias a remainder would give the small values.
    fn up_to(&mut self, bound: u64) -> u64 {
        let Some(span) = bound.checked_add(1) else {
            return self.next();
        };
        // Lemire's method: the high half of a 128-bit product, redrawn in the sliver that would
        // make some values one more likely than the rest.
        let floor = span.wrapping_neg() % span;
        loop {
            let product = u128::from(self.next()) * u128::from(span);
            if (product as u64) >= floor {
                return (product >> 64) as u64;
            }
        }
    }

    /// Uniform in `0..=bound` for a bound of any width: past 64 bits, two values' bits cut to the
    /// bound's width, redrawn while they're past it.
    fn wide_up_to(&mut self, bound: u128) -> u128 {
        if let Ok(narrow) = u64::try_from(bound) {
            return u128::from(self.up_to(narrow));
        }
        let mask = u128::MAX >> bound.leading_zeros();
        loop {
            let bits = (u128::from(self.next()) << 64) | u128::from(self.next());
            if bits & mask <= bound {
                return bits & mask;
            }
        }
    }

    /// Uniform in `[0, 1)`, from the top 53 bits.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 * (1.0 / (1_u64 << 53) as f64)
    }
}

/// `value`'s bits spread over all 64, so inputs a few apart give outputs nothing alike (Stafford's
/// mix 13, SplitMix64's finaliser).
pub(crate) fn mixed(value: u64) -> u64 {
    let bits = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    bits ^ (bits >> 31)
}

#[cfg(test)]
mod tests;
