//! Portable state hash for determinism tests (DESIGN.md §16).
//!
//! Types write their fields in a fixed order; nothing relies on Rust's
//! `std::hash`, whose output is not promised to stay the same across versions.

/// FNV-1a style 64-bit hasher over little-endian words, with a final avalanche.
#[derive(Debug, Clone)]
pub struct StateHasher {
    state: u64,
}

const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01B3;

impl Default for StateHasher {
    fn default() -> Self {
        Self {
            state: OFFSET_BASIS,
        }
    }
}

impl StateHasher {
    /// A fresh hasher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resumes a hasher from a saved running state (see [`StateHasher::state`]).
    #[must_use]
    pub fn from_state(state: u64) -> Self {
        Self { state }
    }

    /// The running state, for incremental digests that are saved and resumed.
    #[must_use]
    pub fn state(&self) -> u64 {
        self.state
    }

    /// Feeds raw bytes.
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(PRIME);
        }
    }

    /// Feeds a `u64` as 8 little-endian bytes.
    pub fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// Feeds an `i64` as 8 little-endian bytes.
    pub fn write_i64(&mut self, value: i64) {
        self.write_bytes(&value.to_le_bytes());
    }

    /// Feeds an `f64` by its exact bit pattern.
    pub fn write_f64(&mut self, value: f64) {
        self.write_u64(value.to_bits());
    }

    /// The hash of everything written so far.
    #[must_use]
    pub fn finish(&self) -> u64 {
        // MurmurHash3 finaliser: spreads FNV's weak high bits.
        let mut z = self.state;
        z ^= z >> 33;
        z = z.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        z ^= z >> 33;
        z = z.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        z ^ (z >> 33)
    }
}

#[cfg(test)]
mod tests {
    use super::StateHasher;

    #[test]
    fn state_hasher_same_input_same_hash() {
        let mut a = StateHasher::new();
        let mut b = StateHasher::new();
        a.write_u64(7);
        b.write_u64(7);
        assert_eq!(a.finish(), b.finish());
    }

    #[test]
    fn state_hasher_order_matters() {
        let mut a = StateHasher::new();
        a.write_u64(1);
        a.write_u64(2);
        let mut b = StateHasher::new();
        b.write_u64(2);
        b.write_u64(1);
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn state_hasher_negative_zero_differs_from_zero() {
        let mut a = StateHasher::new();
        a.write_f64(0.0);
        let mut b = StateHasher::new();
        b.write_f64(-0.0);
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn state_hasher_empty_is_pinned() {
        // Changing this breaks the golden hash: only on purpose.
        assert_eq!(StateHasher::new().finish(), PINNED_EMPTY);
    }

    const PINNED_EMPTY: u64 = 0xEFD0_1F60_BA99_2926;
}
