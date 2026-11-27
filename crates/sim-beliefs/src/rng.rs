//! Seeded random number streams (DESIGN.md §16).
//!
//! Hand-written xoshiro256** so the output never changes with a crate update.
//! Every subsystem or entity derives its own stream from the run seed and a
//! stream key; there is no global generator.

use serde::{Deserialize, Serialize};

/// Identifies one stream: a subsystem tag plus an index within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamKey {
    /// Fixed tag per subsystem. Never reuse or renumber a tag.
    pub subsystem: u32,
    /// Entity or sub-stream index within the subsystem.
    pub index: u64,
}

/// SplitMix64 step: used to expand seeds into generator state.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// One deterministic random stream (xoshiro256**).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RngStream {
    s: [u64; 4],
}

impl RngStream {
    /// Derives the stream for `key` from the run seed.
    #[must_use]
    pub fn derive(seed: u64, key: StreamKey) -> Self {
        let mut mix = seed;
        let a = splitmix64(&mut mix);
        let mut mix = a ^ (u64::from(key.subsystem) << 32) ^ key.index.rotate_left(17);
        let s = [
            splitmix64(&mut mix),
            splitmix64(&mut mix),
            splitmix64(&mut mix),
            splitmix64(&mut mix),
        ];
        // All-zero state is the one invalid state; SplitMix64 cannot produce it
        // for four outputs in a row, but guard anyway.
        if s == [0; 4] {
            return Self { s: [1, 0, 0, 0] };
        }
        Self { s }
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform integer in `0..bound` without modulo bias (Lemire's method).
    /// Returns 0 when `bound` is 0.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let product = u128::from(self.next_u64()) * u128::from(bound);
            // Low half of the 128-bit product decides rejection; truncation intended.
            #[allow(clippy::cast_possible_truncation)]
            let low = product as u64;
            if low >= threshold {
                return (product >> 64) as u64;
            }
        }
    }

    /// Feeds the generator state into a state hash.
    pub fn hash_into(&self, h: &mut crate::hash::StateHasher) {
        for word in self.s {
            h.write_u64(word);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: StreamKey = StreamKey {
        subsystem: 1,
        index: 0,
    };

    #[test]
    fn rng_same_seed_and_key_give_same_sequence() {
        let mut a = RngStream::derive(42, KEY);
        let mut b = RngStream::derive(42, KEY);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn rng_different_index_gives_different_stream() {
        let mut a = RngStream::derive(42, KEY);
        let mut b = RngStream::derive(42, StreamKey { index: 1, ..KEY });
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn rng_different_subsystem_gives_different_stream() {
        let mut a = RngStream::derive(42, KEY);
        let mut b = RngStream::derive(
            42,
            StreamKey {
                subsystem: 2,
                ..KEY
            },
        );
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn rng_output_is_pinned() {
        // Changing this value breaks every seed and save: only on purpose.
        let mut r = RngStream::derive(0, KEY);
        assert_eq!(r.next_u64(), PINNED_FIRST_OUTPUT);
    }

    const PINNED_FIRST_OUTPUT: u64 = 0x6012_7B9F_1CCF_09E0;

    #[test]
    fn rng_below_zero_bound_is_zero() {
        assert_eq!(RngStream::derive(1, KEY).below(0), 0);
    }

    #[test]
    fn rng_below_stays_in_range() {
        let mut r = RngStream::derive(7, KEY);
        assert!((0..10_000).all(|_| r.below(6) < 6));
    }

    #[test]
    fn rng_below_max_bound_works() {
        let mut r = RngStream::derive(7, KEY);
        let _ = r.below(u64::MAX);
    }

    #[test]
    fn rng_below_covers_all_values() {
        let mut r = RngStream::derive(9, KEY);
        let mut seen = [false; 5];
        for _ in 0..1_000 {
            seen[usize::try_from(r.below(5)).unwrap_or(0)] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }
}
