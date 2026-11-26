//! The Frontiers simulation: galaxy, factions, economy, crews, ship and boarding.
//!
//! Headless and deterministic. Nothing in this crate knows about Godot.
//! Stage 0 holds only the spike value the bridge shows on screen.

/// A value computed in the sim and shown by the front end in the Stage 0 spike.
///
/// Sums the integers `1..=n`, saturating at `u64::MAX` instead of overflowing.
#[must_use]
pub fn spike_value(n: u32) -> u64 {
    let n = u64::from(n);
    // n * (n + 1) / 2; one of the two factors is even, so halve it first.
    let (a, b) = if n % 2 == 0 {
        (n / 2, n + 1)
    } else {
        (n, n.div_ceil(2))
    };
    a.saturating_mul(b)
}

#[cfg(test)]
mod tests {
    use super::spike_value;

    #[test]
    fn spike_value_zero_is_zero() {
        assert_eq!(spike_value(0), 0);
    }

    #[test]
    fn spike_value_ten_is_fifty_five() {
        assert_eq!(spike_value(10), 55);
    }

    #[test]
    fn spike_value_max_input_does_not_overflow() {
        let n = u64::from(u32::MAX);
        assert_eq!(spike_value(u32::MAX), n * (n + 1) / 2);
    }
}
