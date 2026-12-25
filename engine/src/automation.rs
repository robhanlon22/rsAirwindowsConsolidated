//! Bound work to the events supplied by the host and a fixed set of slots.
use super::{Block, COUNT, Parameters};
use airwindows_dsp::Precision;

impl Block<'_> {
    /// Render sorted (sample offset, slot, normalized value) changes. Later
    /// writes at the same offset win. Ignore invalid offsets and redundant
    /// echoes so they cannot split a processor's block-relative ramp.
    /// A zero-frame flush applies all values without advancing histories.
    pub fn automate(
        &mut self,
        precision: Precision,
        left: &mut [f64],
        right: &mut [f64],
        changes: impl IntoIterator<Item = (usize, usize, f32)>,
    ) {
        if left.len() != right.len() {
            return;
        }
        let n = left.len();
        let mut events = changes.into_iter().peekable();
        let mut start = 0;
        let mut previous = 0;
        let mut next = self.values;
        while let Some((at, mut index, mut value)) = events.next() {
            if n != 0 && (at >= n || at < previous) {
                continue;
            }
            previous = at;
            let mut touched = 0u64;
            loop {
                if index < COUNT
                    && let Some(x) = self.entry().normalized(index, value)
                {
                    next[index] = x;
                    if self.values[index] == x {
                        touched &= !(1 << index);
                    } else {
                        touched |= 1 << index;
                    }
                }
                let Some((_, i, v)) = events.next_if(|e| e.0 == at) else {
                    break;
                };
                (index, value) = (i, v);
            }
            if touched == 0 {
                continue;
            }
            if n != 0 && start < at {
                self.render(
                    precision,
                    &mut left[start..at],
                    &mut right[start..at],
                    n - at,
                );
                start = at;
            }
            self.bank.revision.publish(|| {
                while touched != 0 {
                    let i = touched.trailing_zeros() as usize;
                    touched &= touched - 1;
                    self.values[i] = next[i];
                    self.bank.values[i]
                        .store(next[i].to_bits(), std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
        if start < n {
            self.render(precision, &mut left[start..], &mut right[start..], 0);
        }
    }
}
