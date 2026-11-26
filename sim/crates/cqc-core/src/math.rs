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
#[inline]
pub fn tanh(x: f32) -> f32 {
    libm::tanhf(x)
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
