//! Fixed-topology feed-forward network with optional Elman memory (NN-01..NN-05, NN-07).
//!
//! Weights are one flat `f32` vector, layer by layer: for each layer the weight matrix in
//! row-major order `W[out][in]`, followed by that layer's biases.

use crate::config::Activation;
use crate::params::Params;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arch {
    pub inputs: usize,
    pub hidden: Vec<usize>,
    pub outputs: usize,
    pub hidden_activation: Activation,
    /// Number of recurrent memory units (included in `inputs` and `outputs`).
    pub memory: usize,
    #[serde(default)]
    pub fast_tanh: bool,
}

impl Arch {
    pub fn from_params(p: &Params) -> Self {
        Arch {
            inputs: p.n_inputs,
            hidden: p.hidden.clone(),
            outputs: p.n_outputs,
            hidden_activation: p.hidden_activation,
            memory: p.memory,
            fast_tanh: p.fast_tanh,
        }
    }

    /// Layer widths including input and output.
    pub fn sizes(&self) -> Vec<usize> {
        let mut v = Vec::with_capacity(self.hidden.len() + 2);
        v.push(self.inputs);
        v.extend_from_slice(&self.hidden);
        v.push(self.outputs);
        v
    }

    pub fn param_count(&self) -> usize {
        self.sizes().windows(2).map(|w| w[0] * w[1] + w[1]).sum()
    }

    pub fn max_width(&self) -> usize {
        self.sizes().into_iter().max().unwrap_or(0)
    }

    /// Per-parameter Xavier bound a = sqrt(6 / (fan_in + fan_out)) and whether it is a bias.
    pub fn param_layout(&self) -> Vec<(f32, bool)> {
        let mut out = Vec::with_capacity(self.param_count());
        for w in self.sizes().windows(2) {
            let a = (6.0 / (w[0] + w[1]) as f32).sqrt();
            out.extend(std::iter::repeat_n((a, false), w[0] * w[1]));
            out.extend(std::iter::repeat_n((a, true), w[1]));
        }
        out
    }

    /// Xavier/Glorot uniform weights, zero biases (SPEC 11.2).
    pub fn init_weights(&self, rng: &mut Rng) -> Vec<f32> {
        self.param_layout()
            .into_iter()
            .map(|(a, bias)| if bias { 0.0 } else { rng.range_f32(-a, a) })
            .collect()
    }
}

/// Pre-allocated buffers for inference (NN-02): no allocation in the hot loop.
#[derive(Debug, Clone)]
pub struct Scratch {
    a: Vec<f32>,
    b: Vec<f32>,
}

impl Scratch {
    pub fn new(arch: &Arch, batch: usize) -> Self {
        let n = arch.max_width() * batch.max(1);
        Scratch {
            a: vec![0.0; n],
            b: vec![0.0; n],
        }
    }
}

/// Deterministic rational tanh approximation (NN-07), max error about 2e-2 near |x| = 3.
#[inline]
pub fn fast_tanh(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
fn tanh(x: f32, fast: bool) -> f32 {
    if fast {
        fast_tanh(x)
    } else {
        crate::math::tanh(x)
    }
}

/// Dot product with 8 independent lanes (vectorizes; the fixed summation order keeps it
/// deterministic across runs and machines).
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0.0f32; 8];
    let ca = a.chunks_exact(8);
    let cb = b.chunks_exact(8);
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for l in 0..8 {
            lanes[l] += x[l] * y[l];
        }
    }
    let mut tail = 0.0f32;
    for (x, y) in ra.iter().zip(rb) {
        tail += x * y;
    }
    ((lanes[0] + lanes[4]) + (lanes[1] + lanes[5]))
        + ((lanes[2] + lanes[6]) + (lanes[3] + lanes[7]))
        + tail
}

/// Batched forward pass (NN-04): `inputs` is `batch` rows of `arch.inputs`, `out` receives
/// `batch` rows of `arch.outputs`. Hidden layers use the configured activation, outputs tanh.
pub fn forward_batch(
    arch: &Arch,
    weights: &[f32],
    inputs: &[f32],
    batch: usize,
    out: &mut [f32],
    scratch: &mut Scratch,
) {
    debug_assert_eq!(weights.len(), arch.param_count());
    let n_layers = arch.hidden.len() + 1;
    let mut in_w = arch.inputs;
    let mut off = 0;
    scratch.a[..batch * in_w].copy_from_slice(&inputs[..batch * in_w]);
    for layer in 0..n_layers {
        let out_w = if layer < arch.hidden.len() {
            arch.hidden[layer]
        } else {
            arch.outputs
        };
        let wmat = &weights[off..off + in_w * out_w];
        let bias = &weights[off + in_w * out_w..off + in_w * out_w + out_w];
        off += in_w * out_w + out_w;
        let last = layer == n_layers - 1;
        {
            let (src, dst) = (&scratch.a, &mut scratch.b);
            for s in 0..batch {
                let x = &src[s * in_w..(s + 1) * in_w];
                let y = &mut dst[s * out_w..(s + 1) * out_w];
                for o in 0..out_w {
                    let row = &wmat[o * in_w..(o + 1) * in_w];
                    let acc = bias[o] + dot(row, x);
                    y[o] = if last {
                        tanh(acc, arch.fast_tanh)
                    } else {
                        match arch.hidden_activation {
                            Activation::Tanh => tanh(acc, arch.fast_tanh),
                            Activation::Relu => acc.max(0.0),
                        }
                    };
                }
            }
        }
        std::mem::swap(&mut scratch.a, &mut scratch.b);
        in_w = out_w;
    }
    out[..batch * in_w].copy_from_slice(&scratch.a[..batch * in_w]);
}

/// Single-sample forward pass.
pub fn forward(
    arch: &Arch,
    weights: &[f32],
    input: &[f32],
    out: &mut [f32],
    scratch: &mut Scratch,
) {
    forward_batch(arch, weights, input, 1, out, scratch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Arch {
        Arch {
            inputs: 2,
            hidden: vec![2],
            outputs: 1,
            hidden_activation: Activation::Tanh,
            memory: 0,
            fast_tanh: false,
        }
    }

    #[test]
    fn default_param_count() {
        let a = Arch {
            inputs: 21,
            hidden: vec![16],
            outputs: 9,
            hidden_activation: Activation::Tanh,
            memory: 0,
            fast_tanh: false,
        };
        assert_eq!(a.param_count(), 505);
    }

    #[test]
    fn known_weights_forward_pass() {
        let a = tiny();
        // Hidden: W = [[0.5, -1.0], [2.0, 0.25]], b = [0.1, -0.2]; output: W = [[1.0, -0.5]], b = [0.3].
        let w = [0.5, -1.0, 2.0, 0.25, 0.1, -0.2, 1.0, -0.5, 0.3];
        let x = [0.8, 0.4];
        let h0 = (0.5f32 * 0.8 - 1.0 * 0.4 + 0.1).tanh();
        let h1 = (2.0f32 * 0.8 + 0.25 * 0.4 - 0.2).tanh();
        let y = (1.0 * h0 - 0.5 * h1 + 0.3).tanh();
        let mut out = [0.0];
        let mut s = Scratch::new(&a, 1);
        forward(&a, &w, &x, &mut out, &mut s);
        assert!((out[0] - y).abs() < 1e-4, "{} vs {y}", out[0]);
    }

    #[test]
    fn relu_hidden() {
        let mut a = tiny();
        a.hidden_activation = Activation::Relu;
        let w = [0.5, -1.0, 2.0, 0.25, 0.1, -0.2, 1.0, -0.5, 0.3];
        let x = [0.8, 0.4];
        let h0 = (0.5f32 * 0.8 - 0.4 + 0.1).max(0.0);
        let h1 = (2.0f32 * 0.8 + 0.1 - 0.2).max(0.0);
        let y = (h0 - 0.5 * h1 + 0.3).tanh();
        let mut out = [0.0];
        forward(&a, &w, &x, &mut out, &mut Scratch::new(&a, 1));
        assert!((out[0] - y).abs() < 1e-4);
    }

    #[test]
    fn batched_equals_unbatched() {
        let a = Arch {
            inputs: 25,
            hidden: vec![24, 16],
            outputs: 13,
            hidden_activation: Activation::Tanh,
            memory: 4,
            fast_tanh: false,
        };
        let mut rng = Rng::new(3);
        let w = a.init_weights(&mut rng);
        let batch = 10;
        let x: Vec<f32> = (0..batch * a.inputs)
            .map(|_| rng.range_f32(-1.0, 1.0))
            .collect();
        let mut yb = vec![0.0; batch * a.outputs];
        forward_batch(&a, &w, &x, batch, &mut yb, &mut Scratch::new(&a, batch));
        let mut s1 = Scratch::new(&a, 1);
        for i in 0..batch {
            let mut y = vec![0.0; a.outputs];
            forward(
                &a,
                &w,
                &x[i * a.inputs..(i + 1) * a.inputs],
                &mut y,
                &mut s1,
            );
            assert_eq!(&yb[i * a.outputs..(i + 1) * a.outputs], &y[..]);
        }
    }

    #[test]
    fn xavier_bounds_and_zero_bias() {
        let a = tiny();
        let w = a.init_weights(&mut Rng::new(1));
        let bound = (6.0f32 / 4.0).sqrt();
        assert!(w[..4].iter().all(|v| v.abs() <= bound));
        assert_eq!(&w[4..6], &[0.0, 0.0]);
    }

    #[test]
    fn fast_tanh_close_and_odd() {
        for i in -60..=60 {
            let x = i as f32 * 0.1;
            assert!((fast_tanh(x) - x.tanh()).abs() < 0.03, "x {x}");
            assert_eq!(fast_tanh(-x), -fast_tanh(x));
        }
    }
}

#[cfg(test)]
mod dot_tests {
    #[test]
    fn dot_matches_naive() {
        let a: Vec<f32> = (0..29).map(|i| i as f32 * 0.25 - 3.0).collect();
        let b: Vec<f32> = (0..29).map(|i| 1.0 - i as f32 * 0.125).collect();
        let naive: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        assert!((super::dot(&a, &b) - naive).abs() < 1e-4);
    }
}
