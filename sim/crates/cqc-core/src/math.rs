//! Portable transcendental functions (pure Rust `libm`), so simulation results do not depend on
//! the platform C library: identical on every Linux node, in CI and in the WebAssembly build
//! (SPEC 12.4 cross-machine SHOULD). `sqrt` and basic arithmetic are IEEE-exact everywhere.

#[inline]
pub fn sin_cos(x: f32) -> (f32, f32) {
    libm::sincosf(x)
}
#[inline]
pub fn sin(x: f32) -> f32 {
    libm::sinf(x)
}
#[inline]
pub fn cos(x: f32) -> f32 {
    libm::cosf(x)
}
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}
/// Rational tanh (Padé 7/6 continued fraction), |error| < 1e-4 (largest just below the clamp at 4.97).
/// Pure arithmetic, so deterministic on every platform, and several times faster than `tanhf`.
#[inline]
pub fn tanh(x: f32) -> f32 {
    if x.abs() >= 4.97 {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    let x2 = x * x;
    let num = x * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2)));
    let den = 135135.0 + x2 * (62370.0 + x2 * (3150.0 + x2 * 28.0));
    (num / den).clamp(-1.0, 1.0)
}
#[inline]
pub fn ln64(x: f64) -> f64 {
    libm::log(x)
}
#[inline]
pub fn cos64(x: f64) -> f64 {
    libm::cos(x)
}
#[inline]
pub fn exp64(x: f64) -> f64 {
    libm::exp(x)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rational_tanh_is_accurate() {
        let mut worst = 0.0f64;
        for i in -100_000..=100_000 {
            let x = i as f32 * 1e-4;
            let e = (super::tanh(x) as f64 - (x as f64).tanh()).abs();
            worst = worst.max(e);
        }
        assert!(worst < 1e-4, "max error {worst}");
        assert_eq!(super::tanh(50.0), 1.0);
        assert_eq!(super::tanh(-50.0), -1.0);
        assert_eq!(super::tanh(0.0), 0.0);
    }
}
