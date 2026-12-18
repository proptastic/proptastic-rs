//! What a search has reached (decisions 66 and 69): for each counter, which of eight buckets its
//! count has fallen in, 1, 2, 3, 4 to 7, 8 to 15, 16 to 31, 32 to 127 and 128 or more. A counter
//! at a bucket is a feature, and an input that reaches one no input before it did is worth keeping.
//!
//! The counts wrap at 256 (R22), so a bucket is read from the count modulo 256: an edge taken 256
//! times reads 0, as if never taken, and one taken 300 times is in the bucket of 44.

/// The bucket a count falls in: none for 0, 0 for one, up to 7 for 128 or more.
pub fn bucket(count: u8) -> Option<u8> {
    match count {
        0 => None,
        1..=3 => Some(count - 1),
        4..=31 => Some(count.ilog2() as u8 + 1),
        32..=127 => Some(6),
        _ => Some(7),
    }
}

/// The features reached so far: for each counter, a bit for each bucket its count has been in.
#[derive(Clone, Debug, Default)]
pub struct Features {
    seen: Vec<u8>,
    count: usize,
    edges: usize,
}

impl Features {
    /// No features reached yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds what `counts`, a [`snapshot`](crate::snapshot) after one input, reached: how many
    /// features it was the first to reach.
    pub fn add(&mut self, counts: &[u8]) -> usize {
        let counters = self.seen.len().max(counts.len());
        self.seen.resize(counters, 0);
        let mut added = 0;
        for (seen, &count) in self.seen.iter_mut().zip(counts) {
            let Some(bucket) = bucket(count) else {
                continue;
            };
            let bit = 1 << bucket;
            if *seen & bit == 0 {
                self.edges += usize::from(*seen == 0);
                *seen |= bit;
                added += 1;
            }
        }
        self.count += added;
        added
    }

    /// How many features, a counter at a bucket, have been reached.
    pub fn count(&self) -> usize {
        self.count
    }

    /// How many counters, the edges, have been reached, proptastic's own among them: what
    /// [`edges`](crate::edges) counts of.
    pub fn edges(&self) -> usize {
        self.edges
    }

    /// The probes reached: the indexes of the counters that have been in a bucket.
    pub fn reached(&self) -> impl Iterator<Item = usize> + '_ {
        self.seen
            .iter()
            .enumerate()
            .filter(|(_, seen)| **seen != 0)
            .map(|(probe, _)| probe)
    }
}

#[cfg(test)]
mod tests;
