//! Each search's seed, from fuzz's (decision N): worker `i`'s stream is SplitMix64 started from
//! `mix64(seed + (i + 1)·γ)`, as Java's `new SplittableRandom(mix64(seed + (i + 1)·γ))`, and each
//! search the worker runs, in turn, takes its next value. Rounds take worker 0's, one a round. The
//! rule is the same in every edition, so one fuzz seed gives the same searches' seeds in each.

/// SplitMix64's step, Java's `SplittableRandom`'s golden gamma.
const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// SplitMix64's finalizer, Java's `SplittableRandom.mix64`.
pub fn mix64(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// One worker's stream of its searches' seeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    state: u64,
}

impl Stream {
    /// Worker `worker`'s stream, from fuzz's `seed`.
    pub fn of(seed: u64, worker: usize) -> Stream {
        let index = (worker as u64).wrapping_add(1);
        Stream {
            state: mix64(seed.wrapping_add(index.wrapping_mul(GAMMA))),
        }
    }

    /// The next search's seed.
    pub fn next_seed(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GAMMA);
        mix64(self.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workers_stream_is_splittable_randoms_from_the_mixed_seed() {
        // SplitMix64's first outputs from a state of 0, as Java's `new SplittableRandom(0)` gives.
        let mut zero = Stream { state: 0 };
        assert_eq!(zero.next_seed(), 0xe220_a839_7b1d_cdaf);
        assert_eq!(zero.next_seed(), 0x6e78_9e6a_a1b9_65f4);
        // Java's `new SplittableRandom(mix64(0x5eed + (i + 1) * γ))`'s first two `nextLong()`s.
        let mut first = Stream::of(0x5eed, 0);
        assert_eq!(first.next_seed(), 0x1282_c5cd_2deb_cee8);
        assert_eq!(first.next_seed(), 0xbed3_0645_e847_c38c);
        let mut second = Stream::of(0x5eed, 1);
        assert_eq!(second.next_seed(), 0x59fe_8d43_528b_b8ad);
        assert_eq!(second.next_seed(), 0x1f1a_2e9f_a1c3_22e8);
        assert_ne!(Stream::of(0x5eed, 0), Stream::of(0x5eee, 0));
    }
}
