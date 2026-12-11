//! Host-independent f32 transcendental functions.
//!
//! `f32::sin` and its kin call the host's C library, whose last bits differ
//! between macOS, Linux, Android and wasm32. The synthesizer computes in f32,
//! so it uses the pure-Rust `libm` forms instead; the crate's `clippy.toml`
//! refuses the `f32` methods. f64 phases call `libm::sin` and its kin directly.
//!
//! `sqrt`, `floor`, `ceil`, `round`, `abs` and the arithmetic operators are
//! correctly rounded by IEEE 754 and stay as they are.

/// The host-independent forms of `f32`'s transcendental methods, named after
/// them with a `d` (deterministic): `x.dsin()` for `x.sin()`.
pub trait DetFloat32: Sized {
    fn dsin(self) -> Self;
    fn dcos(self) -> Self;
    fn dexp(self) -> Self;
    fn dexp2(self) -> Self;
    fn dln(self) -> Self;
    fn dpowf(self, exponent: Self) -> Self;
    fn dtanh(self) -> Self;
}

impl DetFloat32 for f32 {
    #[inline]
    fn dsin(self) -> f32 {
        libm::sinf(self)
    }
    #[inline]
    fn dcos(self) -> f32 {
        libm::cosf(self)
    }
    #[inline]
    fn dexp(self) -> f32 {
        libm::expf(self)
    }
    #[inline]
    fn dexp2(self) -> f32 {
        libm::exp2f(self)
    }
    #[inline]
    fn dln(self) -> f32 {
        libm::logf(self)
    }
    #[inline]
    fn dpowf(self, exponent: f32) -> f32 {
        libm::powf(self, exponent)
    }
    #[inline]
    fn dtanh(self) -> f32 {
        libm::tanhf(self)
    }
}

#[cfg(test)]
mod tests {
    use super::DetFloat32;

    /// Each method is the libm function it names, bit for bit.
    #[test]
    fn det_float32_is_libm_bit_for_bit() {
        let inputs = [-3.25_f32, -1.0, -0.1, 0.0, 0.5, 1.0, 2.0, 7.75, 100.0];
        for x in inputs {
            assert_eq!(x.dsin().to_bits(), libm::sinf(x).to_bits());
            assert_eq!(x.dcos().to_bits(), libm::cosf(x).to_bits());
            assert_eq!(x.dexp().to_bits(), libm::expf(x).to_bits());
            assert_eq!(x.dexp2().to_bits(), libm::exp2f(x).to_bits());
            assert_eq!(x.dtanh().to_bits(), libm::tanhf(x).to_bits());
            let positive = x.abs() + 0.25;
            assert_eq!(positive.dln().to_bits(), libm::logf(positive).to_bits());
            assert_eq!(
                positive.dpowf(1.5).to_bits(),
                libm::powf(positive, 1.5).to_bits()
            );
        }
    }
}
