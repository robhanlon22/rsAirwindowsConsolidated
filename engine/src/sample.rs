/// Host sample conversion at the edge of each native adapter.
/// Reject invalid floats before a recursive filter can retain them.
pub trait Sample: Copy {
    /// True for single-precision host buffers.
    const SINGLE: bool;
    /// Widen a finite sample, flushing subnormals to silence.
    fn input(self) -> f64;
    /// Convert back to host precision, rejecting overflow.
    fn output(x: f64) -> Self;
}

impl Sample for f32 {
    const SINGLE: bool = true;
    fn input(self) -> f64 {
        if self.is_normal() {
            f64::from(self)
        } else {
            0.
        }
    }
    fn output(x: f64) -> Self {
        let x = x as f32;
        if x.is_normal() { x } else { 0. }
    }
}
impl Sample for f64 {
    const SINGLE: bool = false;
    fn input(self) -> f64 {
        airwindows_dsp::Precision::double_input(self)
    }
    fn output(x: f64) -> Self {
        if x.is_normal() { x } else { 0. }
    }
}
