//! An audio callback borrows exactly one prepared processor and control bank.
use super::{
    BYPASS, Bank, COUNT, INPUT, Layout, MONO, OUTPUT, Parameters, Session,
    controls::level_gain,
    rate::{Clock, Converter},
};
use airwindows_dsp::{Effect, Precision, bypass::DryDelay, presets::ActivePreset};
use airwindows_manual::Entry;
use airwindows_panel::Feed;
use atomic_refcell::AtomicRefMut;
use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};

pub(super) struct Prepared {
    effect: Box<dyn Effect>,
    dry: DryDelay,
    converter: Option<Box<Converter>>,
    clock: Clock,
    layout: Layout,
}

impl Prepared {
    pub(super) fn new(
        entry: &Entry,
        clock: Clock,
        layout: Layout,
        feed: &Arc<Feed>,
        active_latency: u32,
    ) -> Self {
        let rate = clock.processor;
        let descriptor = airwindows_processors::entries()
            .nth(entry.index())
            .expect("catalog and processors are pinned together")
            .descriptor();
        debug_assert_eq!(entry.metadata.key, descriptor.key);
        Self {
            effect: Feed::observe(entry.console.then_some(feed), (descriptor.activate)(rate)),
            converter: clock.converter(active_latency),
            dry: DryDelay::new(
                clock.host_latency(descriptor.max_latency_at(rate).max(active_latency)),
            ),
            clock,
            layout,
        }
    }
}

/// A borrow that pins effect identity and history through a callback's automation segments.
pub struct Block<'a> {
    pub(super) bank: &'a Bank,
    state: Option<Box<Prepared>>,
    pub(super) values: [f32; COUNT],
    fixed_latency: Option<u32>,
    active_latency: u32,
    peaks: &'a [AtomicU32; 4],
    // Release the processor borrow before allowing a new callback to recycle its slot.
    _cursor: AtomicRefMut<'a, ActivePreset>,
}

impl Drop for Block<'_> {
    fn drop(&mut self) {
        // Our cursor still owns this bank. No code can fill it until the
        // guard is released and a later callback swaps to a newer bank.
        self.bank.prepared.store(self.state.take());
    }
}

impl fmt::Debug for Block<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Block")
            .field("effect", &self.entry().metadata.name)
            .finish_non_exhaustive()
    }
}

impl Session {
    /// Borrow one processor for a complete callback without waiting.
    ///
    /// Returns `None` if activation has not completed or another block is
    /// live. Dropping the block returns the processor and its history to
    /// the session. Keep the same block across automation segments.
    pub fn block(&self) -> Option<Block<'_>> {
        let mut cursor = self.0.cursor.try_borrow_mut().ok()?;
        let bank = self.0.slots.begin_block(&mut cursor);
        let state = bank.prepared.take()?;
        let active_latency = self.0.active_latency.load(Relaxed);
        let fixed_latency = state.converter.is_some().then_some(active_latency);
        Some(Block {
            bank,
            state: Some(state),
            values: std::array::from_fn(|i| bank.value(i)),
            peaks: &self.0.peaks,
            fixed_latency,
            active_latency,
            _cursor: cursor,
        })
    }
}

impl Block<'_> {
    /// Keep the compensation negotiated during activation for formats
    /// that require a restart. While waiting for the host, pass delayed
    /// dry audio if the newly chosen effect needs a different delay.
    pub fn hold_latency(&mut self) {
        self.fixed_latency = Some(self.active_latency);
    }
    /// Active effect for this block, independent of later UI selection.
    pub fn entry(&self) -> &'static Entry {
        self.bank.entry()
    }
    /// Generation of this callback's processor. Unlike [Session::generation],
    /// this stays fixed if a new effect is published during the block.
    pub fn generation(&self) -> u64 {
        self.bank.generation.load(Relaxed)
    }
    /// Value heard at the next sample.
    pub fn value(&self, index: usize) -> f32 {
        self.values.get(index).copied().unwrap_or(0.)
    }
    /// Apply one change at the boundary between two segments. Returns true on change.
    pub fn set(&mut self, index: usize, value: f32) -> bool {
        let Some(x) = self.entry().normalized(index, value) else {
            return false;
        };
        self.bank.values[index].store(self.generation(), x);
        let previous = std::mem::replace(&mut self.values[index], x);
        x != previous
    }
    /// Restart histories in place.
    pub fn reset(&mut self) {
        if let Some(state) = self.state.as_mut() {
            state.effect.reset();
            state.dry.reset();
            if let Some(converter) = &mut state.converter {
                converter.reset();
            }
        }
    }
    /// Process one segment in place. Pass `0` for a complete callback.
    ///
    /// For a split callback, `remaining` counts the frames after this segment
    /// so ramps can reach the end of the original block. For two segments of
    /// 16 and 48 frames, pass `48` and then `0`.
    ///
    /// Both paths use `f64` storage. The precision selects the processor's
    /// arithmetic. In mono, provide a right scratch slice and take the output
    /// from the left. Empty or unequal slices leave the buffers untouched.
    pub fn render(
        &mut self,
        precision: Precision,
        left: &mut [f64],
        right: &mut [f64],
        remaining: usize,
    ) {
        if left.is_empty() || left.len() != right.len() {
            return;
        }
        let meta = self.entry().metadata;
        let Some(state) = self.state.as_mut() else {
            return;
        };
        let values = &self.values;
        let latency = meta.configured_latency(state.clock.processor, |i| values[i]);
        let pending = self.fixed_latency.is_some_and(|delay| delay != latency);
        let latency = state
            .clock
            .host_latency(self.fixed_latency.unwrap_or(latency));
        state.dry.set_latency(latency);
        if state.layout != Layout::Stereo {
            right.copy_from_slice(left);
        }
        let mut peaks = [0f32; 4];
        for (i, channel) in [&*left, &*right].into_iter().enumerate() {
            peaks[i] = peak(channel);
        }
        if pending || values[BYPASS] != 0. {
            // Freeze the entire wet path, including both filters. The dry
            // path stays at the host rate and skips both trims.
            if latency != 0 {
                for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                    let mut sample = [0.; 2];
                    state.dry.capture(&[*l], &[*r], |_, frame| sample = frame);
                    [*l, *r] = sample;
                }
            }
        } else {
            state.dry.advance(left, right);
            let mut process =
                |values: &[f32; COUNT], left: &mut [f64], right: &mut [f64], remaining| {
                    level(precision, left, right, values[INPUT]);
                    let controls = &values[..meta.params.len()];
                    state.effect.set_block_tail(remaining);
                    if precision.is_single() {
                        state
                            .effect
                            .process_f32(state.clock.processor, controls, left, right);
                    } else {
                        state
                            .effect
                            .process(state.clock.processor, controls, left, right);
                    }
                    if state.layout == Layout::Mono && values[MONO] != 0. {
                        for (l, r) in left.iter_mut().zip(right.iter()) {
                            *l = if precision.is_single() {
                                f64::from((*l as f32 + *r as f32) * 0.5)
                            } else {
                                (*l + *r) * 0.5
                            };
                        }
                    }
                    level(precision, left, right, values[OUTPUT]);
                };
            if let Some(converter) = &mut state.converter {
                converter.render(values, left, right, remaining, process);
            } else {
                process(values, left, right, remaining);
            }
        }
        peaks[2] = peak(left);
        peaks[3] = if state.layout == Layout::Mono {
            peaks[2]
        } else {
            peak(right)
        };
        for (slot, p) in self.peaks.iter().zip(peaks) {
            slot.fetch_max(p.to_bits(), Relaxed);
        }
    }
}

fn peak(samples: &[f64]) -> f32 {
    samples
        .iter()
        .fold(0f32, |a, x| a.max(x.abs() as f32))
        .min(f32::MAX)
}

fn level(precision: Precision, left: &mut [f64], right: &mut [f64], value: f32) {
    let gain = level_gain(value, precision.is_single());
    if gain == 1. {
        return;
    }
    for x in left.iter_mut().chain(right) {
        let y = if precision.is_single() {
            f64::from(*x as f32 * gain as f32)
        } else {
            *x * gain
        };
        *x = Precision::double_input(y);
    }
}
