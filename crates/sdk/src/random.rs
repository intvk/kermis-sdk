//! The room's random numbers: SplitMix64, seeded once per room.
//!
//! A game needs dice, not cryptography, and the same seed has to give the
//! same game (a test, a replay), so a crate would buy nothing: SplitMix64 is
//! a few lines, passes BigCrush, and every seed — zero included — gives a
//! full-period sequence. Constants from Steele, Lea and Flood, "Fast
//! Splittable Pseudorandom Number Generators" (2014), as in Java's
//! `SplittableRandom`.

#[derive(Debug, Clone)]
pub(crate) struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..bound`, by rejecting the top sliver of the range that
    /// would favour small values; `0` for a bound of `0`.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        // The largest multiple of `bound` that fits, minus one.
        let zone = u64::MAX - (u64::MAX % bound + 1) % bound;
        loop {
            let value = self.next_u64();
            if value <= zone {
                return value % bound;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_splitmix64_sequence_for_seed_zero() {
        // The reference outputs for seed 0 (e.g. Vigna's splitmix64.c,
        // Java's `new SplittableRandom(0).nextLong()` sequence).
        let mut random = SplitMix64::new(0);
        assert_eq!(random.next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(random.next_u64(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(random.next_u64(), 0x06C4_5D18_8009_454F);
    }

    #[test]
    fn below_stays_in_range() {
        let mut random = SplitMix64::new(7);
        assert!((0..1000).all(|_| random.below(6) < 6));
        assert_eq!(random.below(0), 0);
        assert_eq!(random.below(1), 0);
    }
}
