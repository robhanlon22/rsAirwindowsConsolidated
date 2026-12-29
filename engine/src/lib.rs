//! Process one Airwindows effect at a time, without a plug-in SDK or a window.
//!
//! A [`Session`] connects the controls, meters, and audio for one instance.
//! Clone the handle for its editor. Create a second session to process another
//! track with independent history.
//!
//! - On a control thread, [choose an effect](Session::new), [parse values](Parameters::parse),
//!   and [activate the session](Session::activate) for the host's rate and layout.
//! - On the audio thread, [borrow one block](Session::block) per callback.
//!   [Render in place](Block::render) or [apply timed changes](Block::automate).
//! - On a control thread, [change effects](Session::select), [save](Session::state)
//!   or [restore](Session::restore) the settings, and release the last handle.
//!
//! # Change the reverb mix halfway through a block
//!
//! Galactic starts fully wet. Parse its fifth control on the control thread.
//! The automation event brings the dry signal back in at frame 32. The
//! processor smooths the change over the remaining frames.
//!
//! ```
//! use airwindows_dsp::Precision;
//! use rs_consolidated::catalog::find;
//! use rs_consolidated::{Layout, Parameters, Session};
//!
//! let reverb = find("Galactic").expect("catalog entry");
//! let session = Session::new(reverb);
//! let mix = reverb.parse(4, "20%").expect("Dry/Wet");
//! assert_eq!(mix, 0.2);
//! assert_eq!(session.activate(44_100.0, Layout::Stereo), Some(0));
//!
//! let mut left = [0.25; 64];
//! let mut right = [-0.25; 64];
//! {
//!     let mut block = session.block().expect("one active callback");
//!     block.automate(Precision::Double, &mut left, &mut right, [(32, 4, mix)]);
//! }
//! assert_eq!(session.value(4), mix);
//! assert!(left[63] > left[31]);
//! assert!(right[63] < right[31]);
//! ```
//!
//! [`Session::activate`] returns the delay in host frames. Here `Some(0)`
//! means the configuration succeeded and needs no latency compensation.
#![forbid(unsafe_code)]
mod automation;
pub mod catalog;
mod controls;
mod rate;
mod render;
mod sample;
pub use sample::Sample;
mod state;

use airwindows_dsp::presets::{ActivePreset, PresetSlots, PresetWriter, Revision};
use airwindows_panel::{Feed, Panel};
use atomic_refcell::AtomicRefCell;
pub use controls::{BYPASS, COUNT, INPUT, MONO, OUTPUT, Parameters, SLOTS, UNITY, gain};
use crossbeam_utils::atomic::AtomicCell;
use rate::Clock;
pub use render::Block;
use render::Prepared;
use state::Snapshot;
pub use state::{EditorSize, STATE_SIZE};

// Only one thread owns an effect at a time. A nullable box is one word.
type Slot = AtomicCell<Option<Box<Prepared>>>;
const _: () = assert!(Slot::is_lock_free());
use catalog::{Entry, GALACTIC, at};
use std::{
    fmt,
    sync::{
        Arc, Mutex,
        atomic::{
            AtomicU32, AtomicU64, AtomicUsize,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
};

/// Native processor rates in Hz. See also [Session::activate_with_conversion].
pub const SAMPLE_RATES: std::ops::RangeInclusive<f64> = 44_100.0..=192_000.0;
/// Largest block size in frames accepted at CLAP, VST3, and AUv3 setup.
pub const MAX_FRAMES: usize = 1 << 20;

/// Native channel arrangement. The effect always has distinct L and R histories.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Layout {
    /// Two inputs and two outputs.
    #[default]
    Stereo,
    /// Duplicate the input and retain both outputs.
    MonoToStereo,
    /// Duplicate the input and use the selected mono fold.
    Mono,
}
impl Layout {
    /// Reject stereo into mono, extra buses and disconnected arrangements.
    pub fn new(inputs: usize, outputs: usize) -> Option<Self> {
        match (inputs, outputs) {
            (2, 2) => Some(Self::Stereo),
            (1, 2) => Some(Self::MonoToStereo),
            (1, 1) => Some(Self::Mono),
            _ => None,
        }
    }
    /// Number of inputs.
    pub fn inputs(self) -> usize {
        if self == Self::Stereo { 2 } else { 1 }
    }
    /// Number of outputs.
    pub fn outputs(self) -> usize {
        if self == Self::Mono { 1 } else { 2 }
    }
}

// A host can suspend a parameter setter between checking the selected effect
// and writing the value. By the time it resumes, *the same bank* may contain a
// different effect with an identical starting value. Compare both the sample
// bits and the low 32 bits of the publication number in one atomic operation.
struct Control(AtomicU64);

impl Control {
    fn new(value: f32) -> Self {
        Self(AtomicU64::new(u64::from(value.to_bits())))
    }
    fn value(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed) as u32)
    }
    // A publisher and the active block each have exclusive use of their bank
    // with respect to recycling. They do not need to retry a concurrent edit.
    fn store(&self, generation: u64, value: f32) {
        self.0.store(Self::word(generation, value), Release);
    }
    fn word(generation: u64, value: f32) -> u64 {
        (generation << 32) | u64::from(value.to_bits())
    }
    fn edit(&self, normalize: impl FnOnce() -> Option<f32>) -> bool {
        let before = self.0.load(Acquire);
        let Some(value) = normalize() else {
            return false;
        };
        self.replace(before, value)
    }
    fn replace(&self, before: u64, value: f32) -> bool {
        let after = Self::word(before >> 32, value);
        self.0
            .compare_exchange(before, after, Relaxed, Relaxed)
            .is_ok()
    }
}

struct Bank {
    generation: AtomicU64,
    selection: AtomicU64,
    index: AtomicUsize,
    values: [Control; COUNT],
    prepared: Slot,
    revision: Revision,
}
impl Bank {
    fn new(entry: &Entry) -> Self {
        Self {
            generation: AtomicU64::new(0),
            selection: AtomicU64::new(0),
            index: AtomicUsize::new(entry.index()),
            values: std::array::from_fn(|i| Control::new(entry.default_value(i))),
            prepared: Slot::new(None),
            revision: Revision::default(),
        }
    }
    fn entry(&self) -> &'static Entry {
        at(self.index.load(Acquire)).unwrap_or(GALACTIC)
    }
    fn value(&self, i: usize) -> f32 {
        self.values.get(i).map_or(0., Control::value)
    }
    fn edit(&self, selection: u64, i: usize, value: f32) -> bool {
        self.values.get(i).is_some_and(|control| {
            control.edit(|| {
                if self.selection.load(Acquire) != selection {
                    return None;
                }
                self.entry().normalized(i, value)
            })
        })
    }
}

struct Shared {
    slots: PresetSlots<Bank>,
    // Only non-real-time operations share this writer. Never hold it across
    // host calls. A reader on the render thread always has its own bank.
    writer: Mutex<PresetWriter>,
    cursor: AtomicRefCell<ActivePreset>,
    feed: Arc<Feed>,
    rate: AtomicU64,
    layout: AtomicUsize,
    active_latency: AtomicU32,
    size: AtomicU64,
    peaks: [AtomicU32; 4],
}

/// A shared effect selection, set of controls, editor size, and meter feed.
///
/// A new session is inactive. Call [`Self::activate`] before the first callback.
/// Each [`Block`] pins the active processor until that block is dropped. A new
/// selection becomes visible to the controls immediately and to audio on a later
/// block. The control thread prepares and retires processors.
#[derive(Clone)]
pub struct Session(Arc<Shared>);

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("effect", &self.entry().metadata.name)
            .field("rate", &self.rate())
            .finish_non_exhaustive()
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new(GALACTIC)
    }
}

impl Session {
    /// Create an inactive session. No effect is allocated until activation.
    ///
    /// # Panics
    /// Panics if the supplied page is absent from this build. Use
    /// [catalog::find] to check an effect name before creating the session.
    pub fn new(entry: &Entry) -> Self {
        let entry = catalog::linked(entry).expect("effect missing from this build");
        Self(Arc::new(Shared {
            slots: PresetSlots::new(|| Bank::new(entry)),
            writer: Mutex::default(),
            cursor: AtomicRefCell::default(),
            feed: Arc::default(),
            rate: AtomicU64::new(0),
            layout: AtomicUsize::new(0),
            active_latency: AtomicU32::new(0),
            // All supported sizes are nonzero. Zero means no view or recall yet.
            size: AtomicU64::new(0),
            peaks: std::array::from_fn(|_| AtomicU32::new(0)),
        }))
    }

    fn current(&self) -> Snapshot {
        let bank = self.0.slots.latest();
        let mut values = [0.; COUNT];
        bank.revision
            .read(|| values = std::array::from_fn(|i| bank.value(i)));
        Snapshot {
            entry: bank.entry(),
            values,
            size: self.size(),
        }
    }
    fn snapshot(&self) -> Snapshot {
        let _writer = self
            .0
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.current()
    }
    fn replace(&self, s: Snapshot) {
        let mut writer = self
            .0
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let size = s.size;
        self.publish(&mut writer, s, None);
        self.set_size(size);
    }
    fn publish(&self, writer: &mut PresetWriter, s: Snapshot, selection: Option<u64>) {
        // Publish the identifiers with the prepared effect. Sampling a second
        // counter after an exchange could give a block the next effect's events.
        let generation = self.generation().wrapping_add(1);
        let rate = f64::from_bits(self.0.rate.load(Relaxed));
        let prepared = (rate != 0.).then(|| {
            Prepared::new(
                s.entry,
                Clock::new(rate),
                self.layout(),
                &self.0.feed,
                self.0.active_latency.load(Relaxed),
            )
        });
        let Ok(()) = self.0.slots.publish(writer, |bank| {
            bank.generation.store(generation, Relaxed);
            bank.selection
                .store(selection.unwrap_or(generation), Relaxed);
            bank.prepared.store(prepared.map(Box::new));
            for (word, x) in bank.values.iter().zip(s.values) {
                word.store(generation, x);
            }
            bank.index.store(s.entry.index(), Release);
            Ok::<_, std::convert::Infallible>(())
        });
    }

    /// Prepare for a fixed project clock, returning the current delay in frames.
    /// Unsupported rates leave an existing activation untouched.
    pub fn activate(&self, rate: f64, layout: Layout) -> Option<u32> {
        if !SAMPLE_RATES.contains(&rate) {
            return None;
        }
        self.activate_with_conversion(rate, layout)
    }

    /// Prepare a host running at 1 kHz through 1 MHz. Native clocks use
    /// [the same path as usual](Self::activate). Other clocks use a pair of
    /// linear-phase filters and report the total delay in host frames.
    /// Converted sessions hold that delay until the host reactivates them.
    pub fn activate_with_conversion(&self, rate: f64, layout: Layout) -> Option<u32> {
        if !(1_000.0..=1_000_000.0).contains(&rate) {
            return None;
        }
        let clock = Clock::new(rate);
        if !SAMPLE_RATES.contains(&clock.processor) {
            return None;
        }
        let mut writer = self
            .0
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.0.rate.store(rate.to_bits(), Release);
        self.0.layout.store(layout as usize, Release);
        let state = self.current();
        let latency = state
            .entry
            .metadata
            .configured_latency(clock.processor, |i| state.values[i]);
        self.0.active_latency.store(latency, Release);
        self.publish(&mut writer, state, Some(self.selection()));
        Some(clock.host_latency(latency))
    }
    /// Prepare a fresh effect with its default controls on a control thread.
    ///
    /// Input and output trims, bypass, mono output, and editor size survive a
    /// selection. The old processor's tail ends when audio adopts the new one.
    /// A page absent from this build leaves the session unchanged.
    pub fn select(&self, entry: &'static Entry) {
        let Some(entry) = catalog::linked(entry) else {
            return;
        };
        let mut writer = self
            .0
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut s = self.current();
        s.entry = entry;
        for (i, x) in s.values[..SLOTS].iter_mut().enumerate() {
            *x = entry.default_value(i);
        }
        self.publish(&mut writer, s, None);
    }

    /// Most recently published effect, including pending changes.
    pub fn entry(&self) -> &'static Entry {
        self.0.slots.latest().entry()
    }
    /// Processor generation. Activation, selection, and restore each advance it.
    /// For a retained UI control, use [`Self::selection`] instead.
    pub fn generation(&self) -> u64 {
        self.0.slots.latest().generation.load(Acquire)
    }
    /// Identity of a selection or restored state. Reconfiguring the same
    /// effect for another bus layout or sample rate keeps its controls valid.
    pub fn selection(&self) -> u64 {
        self.0.slots.latest().selection.load(Acquire)
    }
    /// Apply an edit from a retained host control.
    ///
    /// Uses the same validation as [`Self::set`] and also returns `false` when
    /// the supplied [selection](Self::selection) no longer owns this slot.
    pub fn set_for_selection(&self, selection: u64, index: usize, value: f32) -> bool {
        self.0.slots.latest().edit(selection, index, value)
    }
    /// Clock in Hz. Inactive instances display timings at 44.1 kHz.
    pub fn rate(&self) -> f64 {
        match self.0.rate.load(Acquire) {
            0 => 44_100.,
            bits => f64::from_bits(bits),
        }
    }
    /// Negotiated bus layout.
    pub fn layout(&self) -> Layout {
        match self.0.layout.load(Acquire) {
            1 => Layout::MonoToStereo,
            2 => Layout::Mono,
            _ => Layout::Stereo,
        }
    }
    /// Current delay in host samples, including setup menus and conversion.
    pub fn latency(&self) -> u32 {
        let clock = Clock::new(self.rate());
        clock.host_latency(self.processor_latency(clock))
    }
    /// Whether a fixed-latency host needs to reactivate this session.
    /// Even changes smaller than one host sample can shift the filter phase.
    pub fn latency_changed(&self) -> bool {
        self.processor_latency(Clock::new(self.rate())) != self.0.active_latency.load(Acquire)
    }
    fn processor_latency(&self, clock: Clock) -> u32 {
        let bank = self.0.slots.latest();
        bank.entry()
            .metadata
            .configured_latency(clock.processor, |i| bank.value(i))
    }
    /// Current control value or zero for an invalid ID.
    pub fn value(&self, index: usize) -> f32 {
        self.0.slots.latest().value(index)
    }
    /// Write a normalized value to a zero-based slot without waiting.
    ///
    /// Returns `false` for an unused slot, a nonfinite value, or a lost race
    /// with another writer. Finite values clamp to the unit interval. A block
    /// already in progress keeps its own copy. Use [`Block::set`] to change it.
    pub fn set(&self, index: usize, value: f32) -> bool {
        let bank = self.0.slots.latest();
        bank.edit(bank.selection.load(Acquire), index, value)
    }
    /// Finish a host ramp only if its last rendered sample still belongs to
    /// the active processor. A preset change or an intervening manual edit
    /// must win over a late reset. Never waits for a concurrent writer.
    pub fn finish_ramp(&self, generation: u64, index: usize, rendered: f32, target: f32) -> bool {
        let bank = self.0.slots.latest();
        if bank.generation.load(Acquire) != generation {
            return false;
        }
        let Some(value) = bank.entry().normalized(index, target) else {
            return false;
        };
        bank.values[index].replace(Control::word(generation, rendered), value)
    }
    /// Last accepted or restored size, including an explicit default size.
    /// A new session has no preference until the host sets or restores one.
    pub fn saved_size(&self) -> Option<EditorSize> {
        let packed = self.0.size.load(Relaxed);
        (packed != 0).then(|| EditorSize::unpack(packed))
    }
    /// Last accepted host window size, or the editor default on first use.
    pub fn size(&self) -> EditorSize {
        self.saved_size().unwrap_or_default()
    }
    /// Remember a host resize without reactivating the signal path.
    pub fn set_size(&self, size: EditorSize) {
        self.0.size.store(size.constrained().pack(), Relaxed);
    }
    /// Bind the real console editor to this instance's normalized controls and meter feed.
    pub fn panel(&self) -> Panel {
        let session = self.clone();
        Panel {
            desc: self.entry().metadata,
            value: Box::new(move |index| session.value(index)),
            reader: Feed::subscribe(Some(&self.0.feed)),
        }
    }
    /// Peak amplitudes since the last read in input L/R, output L/R order.
    pub fn take_peaks(&self) -> [f32; 4] {
        self.0
            .peaks
            .each_ref()
            .map(|v| f32::from_bits(v.swap(0, Relaxed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settling_a_ramp_checks_the_processor_and_last_rendered_value() {
        let session = Session::default();
        let generation = session.generation();
        assert!(session.set(OUTPUT, 0.25));
        assert!(!session.finish_ramp(generation, OUTPUT, 0.5, 1.));
        assert!(!session.finish_ramp(generation, OUTPUT, 0.25, f32::NAN));
        assert!(!session.finish_ramp(generation, COUNT, 0., 1.));
        assert!(session.finish_ramp(generation, OUTPUT, 0.25, 0.75));
        let state = session.state();
        assert!(session.restore(&state).is_some());
        assert!(!session.finish_ramp(generation, OUTPUT, 0.75, 1.));
        assert_eq!(session.value(OUTPUT), 0.75);
    }

    #[test]
    fn a_delayed_edit_cannot_overwrite_an_identical_value_in_a_recycled_bank() {
        let session = Session::default();
        // With no render in progress, successive publications alternate
        // between the same two pending banks.
        session.select(GALACTIC);
        let old = session.0.slots.latest();
        let before = old.value(0);
        let selected = session.selection();
        let accepted = old.values[0].edit(|| {
            assert_eq!(old.selection.load(Acquire), selected);
            let value = old.entry().normalized(0, 0.91);
            // Model a thread switch after validation and before the write.
            session.select(airwindows_manual::find("PurestGain").expect("catalog"));
            session.select(GALACTIC);
            assert!(std::ptr::eq(old, session.0.slots.latest()));
            assert_eq!(session.value(0), before);
            value
        });
        assert!(!accepted);
        assert_eq!(session.value(0), before);
        assert!(session.set_for_selection(session.selection(), 0, 0.91));
    }
}
