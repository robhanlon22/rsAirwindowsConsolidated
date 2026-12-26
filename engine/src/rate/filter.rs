//! An interpolator and decimator share the same linear-phase response.
//! Lay out each interpolation phase contiguously so no zero-stuffed stream
//! is ever built. Both rings present the newest sample first.
use airwindows_dsp::Precision;
use std::f64::consts::PI;

type Frame = [f64; 2];
/// Group delay of each filter in frames of the slower clock.
pub(super) const DELAY: usize = 64;

pub(super) struct Fir {
    coefficients: Box<[f64]>,
    taps: usize,
    history: Box<[Frame]>,
    first: usize,
}

impl Fir {
    pub(super) fn pair(factor: usize, padding: usize) -> (Self, Self) {
        // A four-term Blackman-Harris window. Leave a transition band below
        // the slower Nyquist limit, including when the effect generates new
        // harmonics on the faster side.
        const CUTOFF: f64 = 0.94;
        let center = DELAY * factor;
        let mut kernel = vec![0.; 2 * center + 1];
        for (i, tap) in kernel.iter_mut().enumerate() {
            let x = PI * i.abs_diff(center) as f64 / factor as f64;
            let p = x / DELAY as f64;
            let window =
                0.35875 + 0.48829 * p.cos() + 0.14128 * (2. * p).cos() + 0.01168 * (3. * p).cos();
            *tap = if i == center {
                CUTOFF
            } else {
                (CUTOFF * x).sin() / x
            } * window;
        }
        let width = 2 * DELAY + 1;
        let mut phases = vec![0.; width * factor];
        for (i, row) in phases.chunks_exact_mut(width).enumerate() {
            // Constant input stays constant on every phase.
            let sum: f64 = kernel[i..].iter().step_by(factor).sum();
            for (out, tap) in row.iter_mut().zip(kernel[i..].iter_mut().step_by(factor)) {
                *out = *tap / sum;
                *tap = *out / factor as f64;
            }
        }
        let up = Self::new(phases, width);
        let down = Self::new(kernel, 2 * center + 1 + padding);
        (up, down)
    }

    fn new(coefficients: Vec<f64>, taps: usize) -> Self {
        Self {
            coefficients: coefficients.into_boxed_slice(),
            taps,
            history: vec![[0.; 2]; 2 * taps].into_boxed_slice(),
            first: 0,
        }
    }

    pub(super) fn reset(&mut self) {
        self.history.fill([0.; 2]);
        self.first = 0;
    }

    #[inline]
    pub(super) fn push(&mut self, frame: Frame) {
        if self.first == 0 {
            self.first = self.taps;
        }
        self.first -= 1;
        self.history[self.first] = frame;
        self.history[self.first + self.taps] = frame;
    }

    #[inline]
    pub(super) fn interpolate(&self, phase: usize) -> Frame {
        let start = self.taps * phase;
        self.sum(&self.coefficients[start..start + self.taps], 0)
    }

    #[inline]
    pub(super) fn decimate(&self) -> Frame {
        self.sum(&self.coefficients, self.taps - self.coefficients.len())
    }

    #[inline]
    fn sum(&self, weights: &[f64], skip: usize) -> Frame {
        // Independent accumulators let the CPU pipeline long filters on
        // both channels without target-specific intrinsics.
        let start = self.first + skip;
        let (frames, rest) = self.history[start..start + weights.len()].as_chunks::<4>();
        let (rows, tail) = weights.as_chunks::<4>();
        let mut partial = [[0.; 2]; 4];
        for (row, group) in rows.iter().zip(frames) {
            for i in 0..4 {
                partial[i][0] += row[i] * group[i][0];
                partial[i][1] += row[i] * group[i][1];
            }
        }
        let mut out = [0.; 2];
        for [l, r] in partial {
            out[0] += l;
            out[1] += r;
        }
        for (&w, &[l, r]) in tail.iter().zip(rest) {
            out[0] += w * l;
            out[1] += w * r;
        }
        out.map(Precision::double_input)
    }
}
