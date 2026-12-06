//! "Follow a model": a counter that batches its increments, with a bug in the batching, and its
//! fix.

// snippet: following-batched-counter
/// Counts, adding increments to the total four at a time.
#[derive(Debug, Default)]
pub struct BatchedCounter {
    total: u64,
    pending: u64,
}

impl BatchedCounter {
    pub fn increment(&mut self) {
        self.pending += 1;
        if self.pending == 4 {
            self.pending = 0;
            self.total += self.pending;
        }
    }

    pub fn reset(&mut self) {
        self.total = 0;
        self.pending = 0;
    }

    pub fn get(&self) -> u64 {
        self.total + self.pending
    }
}
// end snippet

/// The counter with its two lines swapped.
pub mod fixed {
    // snippet: following-batched-counter-fixed
    /// Counts, adding increments to the total four at a time.
    #[derive(Debug, Default)]
    pub struct BatchedCounter {
        total: u64,
        pending: u64,
    }

    impl BatchedCounter {
        pub fn increment(&mut self) {
            self.pending += 1;
            if self.pending == 4 {
                self.total += self.pending;
                self.pending = 0;
            }
        }

        pub fn reset(&mut self) {
            self.total = 0;
            self.pending = 0;
        }

        pub fn get(&self) -> u64 {
            self.total + self.pending
        }
    }
    // end snippet
}
