//! The synthesizer's noise generator.
//!
//! The composer draws its choices from SHA-256 (`hash01`, stateless, in
//! `inku-onpu-compose`); the synthesizer needs millions of values a second,
//! so it uses SplitMix64, which only adds, shifts, xors and multiplies 64-bit
//! integers and gives the same numbers on every host. A noise source starts
//! from the layer number, the note number and the position in the loop, never
//! from the clock, so a loop plays the same noise every time round.

/// SplitMix64 (Steele, Lea and Flood 2014; the constants of Vigna's
/// reference `splitmix64.c`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

const GOLDEN_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

impl SplitMix64 {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// A generator started from several integers (layer, note, position…).
    /// Each part is folded in through one SplitMix64 step, so `[a, b]` and
    /// `[b, a]` start different streams.
    #[must_use]
    pub fn from_parts(parts: &[u64]) -> Self {
        let mut state = 0_u64;
        for &part in parts {
            state = Self::new(state ^ part).next_u64();
        }
        Self::new(state)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN_GAMMA);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A value in `[0, 1)` with 24 random bits (every value is an exact f32).
    pub fn next_unit_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / 16_777_216.0)
    }

    /// A value in `[-1, 1)` with 24 random bits.
    pub fn next_signed_f32(&mut self) -> f32 {
        self.next_unit_f32() * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::SplitMix64;

    /// The first outputs for seed 1234567, as the reference `splitmix64.c` gives them.
    #[test]
    fn splitmix64_matches_the_reference_sequence() {
        let mut generator = SplitMix64::new(1_234_567);
        let outputs: Vec<u64> = (0..5).map(|_| generator.next_u64()).collect();
        assert_eq!(
            outputs,
            [
                6_457_827_717_110_365_317,
                3_203_168_211_198_807_973,
                9_817_491_932_198_370_423,
                4_593_380_528_125_082_431,
                16_408_922_859_458_223_821,
            ]
        );
        let mut a = SplitMix64::from_parts(&[1, 2, 3]);
        let mut b = SplitMix64::from_parts(&[3, 2, 1]);
        assert_ne!(a.next_u64(), b.next_u64());
        let unit = SplitMix64::new(7).next_unit_f32();
        assert!((0.0..1.0).contains(&unit));
    }
}
