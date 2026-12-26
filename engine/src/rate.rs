//! Integer clock ratios keep fractional host clocks exact and preserve phase
//! even across one-frame callbacks. All storage belongs to a prepared effect.
mod filter;

use super::{COUNT, SAMPLE_RATES};
use filter::{DELAY, Fir};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub(super) struct Clock {
    pub(super) processor: f64,
    ratio: Option<Ratio>,
}

// Direction from host to processor. At most one side needs to keep a
// fractional position between callbacks.
#[derive(Clone, Copy)]
enum Ratio {
    Up(usize),
    Down(usize),
}

impl Clock {
    pub(super) fn new(host: f64) -> Self {
        let (processor, ratio) = if host < *SAMPLE_RATES.start() {
            let n = (SAMPLE_RATES.start() / host).ceil();
            (host * n, Some(Ratio::Up(n as usize)))
        } else if host > *SAMPLE_RATES.end() {
            let n = (host / SAMPLE_RATES.end()).ceil();
            (host / n, Some(Ratio::Down(n as usize)))
        } else {
            (host, None)
        };
        Self { processor, ratio }
    }

    pub(super) fn host_latency(self, samples: u32) -> u32 {
        let filters = (2 * DELAY) as u32;
        match self.ratio {
            None => samples,
            Some(Ratio::Up(n)) => filters + samples.div_ceil(n as u32),
            Some(Ratio::Down(n)) => (filters + samples) * n as u32,
        }
    }

    pub(super) fn converter(self, latency: u32) -> Option<Box<Converter>> {
        let ratio = self.ratio?;
        let (factor, padding, stride) = match ratio {
            Ratio::Up(n) => {
                // Read the first phase after consuming a full group. Also
                // delay a fractional effect latency to the next host frame.
                let extra = (latency as usize).next_multiple_of(n) - latency as usize;
                (n, n - 1 + extra, n)
            }
            Ratio::Down(n) => (n, 0, 1),
        };
        let (up, down) = Fir::pair(factor, padding);
        Some(Box::new(Converter {
            ratio,
            phase: 0,
            up,
            down,
            controls: Controls::new(stride),
            left: vec![0.; CAPACITY].into_boxed_slice(),
            right: vec![0.; CAPACITY].into_boxed_slice(),
        }))
    }
}

type Values = [f32; COUNT];

// Every automation segment has a constant set of controls. Delay the audible
// settings by the input filter's group delay, without delaying publication
// back to the host. A decimated stream samples controls on the first tick
// at or after each change. Even adversarial automation needs at most one
// change per slow frame in the queue, plus the current segment.
struct Controls {
    delay: usize,
    runs: VecDeque<(usize, Values)>,
}

impl Controls {
    fn new(stride: usize) -> Self {
        Self {
            delay: DELAY * stride,
            runs: VecDeque::with_capacity(DELAY + 1),
        }
    }

    fn render(
        &mut self,
        values: &Values,
        left: &mut [f64],
        right: &mut [f64],
        remaining: usize,
        mut process: impl FnMut(&Values, &mut [f64], &mut [f64], usize),
    ) {
        if left.is_empty() {
            return;
        }
        if self.runs.is_empty() {
            self.runs.push_back((self.delay, *values));
        }
        if let Some((len, last)) = self.runs.back_mut()
            && last == values
        {
            *len += left.len();
        } else {
            self.runs.push_back((left.len(), *values));
        }
        let mut start = 0;
        while start < left.len() {
            let (len, settings) = &mut self.runs[0];
            let count = (*len).min(left.len() - start);
            let end = start + count;
            let tail = remaining.saturating_add(left.len() - end);
            process(
                settings,
                &mut left[start..end],
                &mut right[start..end],
                tail,
            );
            start = end;
            *len -= count;
            if *len == 0 {
                self.runs.pop_front();
            }
        }
    }
}

// Bound the workspace even for a million-frame offline callback at 1 kHz.
const CAPACITY: usize = 4096;

pub(super) struct Converter {
    ratio: Ratio,
    phase: usize,
    up: Fir,
    down: Fir,
    controls: Controls,
    left: Box<[f64]>,
    right: Box<[f64]>,
}

impl Converter {
    pub(super) fn reset(&mut self) {
        self.phase = 0;
        self.up.reset();
        self.down.reset();
        self.controls.runs.clear();
    }

    pub(super) fn render(
        &mut self,
        values: &Values,
        left: &mut [f64],
        right: &mut [f64],
        remaining: usize,
        mut process: impl FnMut(&Values, &mut [f64], &mut [f64], usize),
    ) {
        let frames = left.len().saturating_add(remaining);
        let (size, mut tail) = match self.ratio {
            Ratio::Up(n) => (CAPACITY / n, frames.saturating_mul(n)),
            Ratio::Down(n) => (
                CAPACITY,
                frames.saturating_sub((n - self.phase) % n).div_ceil(n),
            ),
        };
        for (l, r) in left.chunks_mut(size).zip(right.chunks_mut(size)) {
            let mut count = 0;
            let mut phase = self.phase;
            for (&a, &b) in l.iter().zip(&*r) {
                match self.ratio {
                    Ratio::Up(n) => {
                        self.up.push([a, b]);
                        for p in 0..n {
                            [self.left[count], self.right[count]] = self.up.interpolate(p);
                            count += 1;
                        }
                    }
                    Ratio::Down(n) => {
                        self.down.push([a, b]);
                        if phase == 0 {
                            [self.left[count], self.right[count]] = self.down.decimate();
                            count += 1;
                        }
                        phase = (phase + 1) % n;
                    }
                }
            }
            tail -= count;
            self.controls.render(
                values,
                &mut self.left[..count],
                &mut self.right[..count],
                tail,
                &mut process,
            );
            let mut read = 0;
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let frame = match self.ratio {
                    Ratio::Up(n) => {
                        for _ in 0..n {
                            self.down.push([self.left[read], self.right[read]]);
                            read += 1;
                        }
                        self.down.decimate()
                    }
                    Ratio::Down(n) => {
                        if self.phase == 0 {
                            self.up.push([self.left[read], self.right[read]]);
                            read += 1;
                        }
                        let frame = self.up.interpolate(self.phase);
                        self.phase = (self.phase + 1) % n;
                        frame
                    }
                };
                [*a, *b] = frame;
            }
            debug_assert_eq!(read, count);
        }
    }
}
