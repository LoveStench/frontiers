//! Integer geometry and random helpers for generation. Positions are whole
//! map units and distances use integer square roots, so a galaxy is the same
//! on every platform without relying on float behaviour.

use serde::{Deserialize, Serialize};

use crate::rng::RngStream;

/// A position in map units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Squared distance (exact for any map; saturates at `u64::MAX`).
    #[must_use]
    pub fn dist2(self, other: Self) -> u64 {
        let dx = u128::from((i64::from(self.x) - i64::from(other.x)).unsigned_abs());
        let dy = u128::from((i64::from(self.y) - i64::from(other.y)).unsigned_abs());
        u64::try_from(dx * dx + dy * dy).unwrap_or(u64::MAX)
    }

    /// Distance rounded up to a whole unit.
    #[must_use]
    pub fn dist_ceil(self, other: Self) -> u32 {
        let d2 = self.dist2(other);
        let root = d2.isqrt();
        let up = if root * root == d2 { root } else { root + 1 };
        u32::try_from(up).unwrap_or(u32::MAX)
    }

    /// The point `num/den` of the way from `self` to `other`.
    #[must_use]
    pub fn lerp(self, other: Self, num: i32, den: i32) -> Self {
        let step = |a: i32, b: i32| a + (b - a) * num / den.max(1);
        Self::new(step(self.x, other.x), step(self.y, other.y))
    }
}

/// The point at `distance` and `degrees` from `centre`. Uses `libm` so the
/// rounding is the same everywhere.
#[must_use]
pub fn polar(centre: Point, distance: u32, degrees: i64) -> Point {
    let radians = degrees_as_f64(degrees).to_radians();
    let d = f64::from(distance);
    Point::new(
        centre.x + round_i32(d * libm::cos(radians)),
        centre.y + round_i32(d * libm::sin(radians)),
    )
}

// Degrees stay far below 2^53, so the conversion is exact.
#[allow(clippy::cast_precision_loss)]
fn degrees_as_f64(degrees: i64) -> f64 {
    degrees as f64
}

// Map coordinates are a few thousand units at most.
#[allow(clippy::cast_possible_truncation)]
fn round_i32(value: f64) -> i32 {
    libm::round(value) as i32
}

/// A whole number in `min..=max`.
pub fn range(rng: &mut RngStream, [min, max]: [u32; 2]) -> u32 {
    let span = u64::from(max.saturating_sub(min)) + 1;
    min + u32::try_from(rng.below(span)).unwrap_or(0)
}

/// A whole number in `-limit..=limit`.
pub fn jitter(rng: &mut RngStream, limit: u32) -> i32 {
    let roll = rng.below(u64::from(limit) * 2 + 1);
    i32::try_from(roll).unwrap_or(0) - i32::try_from(limit).unwrap_or(0)
}

/// An index in `0..len` (`len` must be above 0).
pub fn index(rng: &mut RngStream, len: usize) -> usize {
    usize::try_from(rng.below(len as u64)).unwrap_or(0)
}

/// An index picked with chance proportional to its weight, or `None` if
/// every weight is 0.
pub fn weighted(rng: &mut RngStream, weights: &[u32]) -> Option<usize> {
    let total: u64 = weights.iter().map(|w| u64::from(*w)).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.below(total);
    for (i, w) in weights.iter().enumerate() {
        let w = u64::from(*w);
        if roll < w {
            return Some(i);
        }
        roll -= w;
    }
    None
}

/// Fisher-Yates shuffle.
pub fn shuffle<T>(rng: &mut RngStream, items: &mut [T]) {
    for i in (1..items.len()).rev() {
        items.swap(i, index(rng, i + 1));
    }
}

/// A point in the disc of `radius` around `centre`, chosen from `tries`
/// random candidates as the one farthest from every point in `taken`
/// (best-candidate sampling: an even spread without a grid look).
pub fn spread_point(
    rng: &mut RngStream,
    centre: Point,
    radius: u32,
    taken: &[Point],
    tries: u32,
) -> Point {
    let mut best = centre;
    let mut best_gap = 0;
    for _ in 0..tries.max(1) {
        let p = in_disc(rng, centre, radius);
        let gap = taken.iter().map(|t| t.dist2(p)).min().unwrap_or(u64::MAX);
        if gap > best_gap {
            best = p;
            best_gap = gap;
        }
    }
    best
}

fn in_disc(rng: &mut RngStream, centre: Point, radius: u32) -> Point {
    let r2 = u64::from(radius).pow(2);
    loop {
        let p = Point::new(
            centre.x + jitter(rng, radius),
            centre.y + jitter(rng, radius),
        );
        if p.dist2(centre) <= r2 {
            return p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::StreamKey;

    fn rng() -> RngStream {
        RngStream::derive(
            9,
            StreamKey {
                subsystem: 99,
                index: 0,
            },
        )
    }

    #[test]
    fn dist_ceil_exact_and_rounded_up() {
        let o = Point::new(0, 0);
        assert_eq!(o.dist_ceil(Point::new(3, 4)), 5);
        assert_eq!(o.dist_ceil(Point::new(1, 1)), 2);
        assert_eq!(o.dist_ceil(o), 0);
    }

    #[test]
    fn dist_ceil_extreme_points_do_not_overflow() {
        let a = Point::new(i32::MIN, i32::MIN);
        let b = Point::new(i32::MAX, i32::MAX);
        assert!(a.dist_ceil(b) > 0);
    }

    #[test]
    fn lerp_midpoint_and_ends() {
        let a = Point::new(0, 0);
        let b = Point::new(10, -20);
        assert_eq!(a.lerp(b, 1, 2), Point::new(5, -10));
        assert_eq!(a.lerp(b, 0, 2), a);
        assert_eq!(a.lerp(b, 2, 2), b);
    }

    #[test]
    fn polar_quarter_turn_points_down_the_y_axis() {
        assert_eq!(polar(Point::new(1, 1), 10, 90), Point::new(1, 11));
        assert_eq!(polar(Point::new(0, 0), 10, 0), Point::new(10, 0));
    }

    #[test]
    fn range_stays_inside_bounds() {
        let mut r = rng();
        assert!((0..200).all(|_| (3..=5).contains(&range(&mut r, [3, 5]))));
        assert_eq!(range(&mut r, [7, 7]), 7);
    }

    #[test]
    fn jitter_stays_inside_limit() {
        let mut r = rng();
        assert!((0..200).all(|_| jitter(&mut r, 4).abs() <= 4));
        assert_eq!(jitter(&mut r, 0), 0);
    }

    #[test]
    fn weighted_never_picks_zero_weight() {
        let mut r = rng();
        assert!(
            (0..200).all(|_| weighted(&mut r, &[0, 3, 0, 1]).is_some_and(|i| i == 1 || i == 3))
        );
        assert_eq!(weighted(&mut r, &[0, 0]), None);
        assert_eq!(weighted(&mut r, &[]), None);
    }

    #[test]
    fn shuffle_keeps_every_item() {
        let mut items: Vec<u32> = (0..20).collect();
        shuffle(&mut rng(), &mut items);
        let mut sorted = items.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
        assert_ne!(items, sorted);
    }

    #[test]
    fn spread_point_stays_in_disc_and_avoids_taken() {
        let mut r = rng();
        let centre = Point::new(50, 50);
        let taken = [centre];
        let p = spread_point(&mut r, centre, 20, &taken, 16);
        assert!(p.dist2(centre) <= 400);
        assert!(p.dist2(centre) > 0);
    }
}
