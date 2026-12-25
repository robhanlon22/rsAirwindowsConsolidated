//! One selectable Airwindows effect, independent of plug-in SDKs and graphics.
//!
//! Select effects, activate and restore sessions on a control thread. Use
//! [Session::block] once per callback. The audio thread only swaps indices
//! and borrows preallocated storage. The control thread retires old effects.
//!
//! # Example
//!
//! ```
//! use airwindows_dsp::Precision;
//! use rs_consolidated::{Layout, Session};
//! use rs_consolidated_catalog::find;
//!
//! let session = Session::new(find("PurestGain").expect("catalog entry"));
//! let latency = session.activate(48_000., Layout::Stereo).expect("supported rate");
//! assert_eq!(latency, 0);
//! let mut left = [0.25; 64];
//! let mut right = [-0.25; 64];
//! let mut block = session.block().expect("one audio thread");
//! block.render(Precision::Double, &mut left, &mut right, 0);
//! ```
#![forbid(unsafe_code)]
mod automation;
mod controls;
mod render;
mod sample;
pub use sample::Sample;
mod state;

use airwindows_dsp::presets::{ActivePreset, PresetSlots, PresetWriter, Revision};
use airwindows_panel::{Feed, Panel};
use atomic_refcell::AtomicRefCell;
pub use controls::{BYPASS, COUNT, INPUT, MONO, OUTPUT, Parameters, SLOTS, UNITY, gain};
use crossbeam_utils::atomic::AtomicCell;
pub use render::Block;
use render::Prepared;
use state::Snapshot;
pub use state::{EditorSize, STATE_SIZE};

// Only one thread owns an effect at a time. A nullable box is one word.
type Slot = AtomicCell<Option<Box<Prepared>>>;
const _: () = assert!(Slot::is_lock_free());
use rs_consolidated_catalog::{Entry, GALACTIC, at};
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

/// Supported host rates, in Hz.
pub const SAMPLE_RATES: std::ops::RangeInclusive<f64> = 44_100.0..=192_000.0;
/// A defensible upper limit on frames per callback, including offline bounces.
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

struct Bank {
    generation: AtomicU64,
    selection: AtomicU64,
    index: AtomicUsize,
    values: [AtomicU32; COUNT],
    prepared: Slot,
    revision: Revision,
}
impl Bank {
    fn new(entry: &Entry) -> Self {
        Self {
            generation: AtomicU64::new(0),
            selection: AtomicU64::new(0),
            index: AtomicUsize::new(entry.index()),
            values: std::array::from_fn(|i| AtomicU32::new(entry.default_value(i).to_bits())),
            prepared: Slot::new(None),
            revision: Revision::default(),
        }
    }
    fn entry(&self) -> &'static Entry {
        at(self.index.load(Acquire)).unwrap_or(GALACTIC)
    }
    fn value(&self, i: usize) -> f32 {
        self.values
            .get(i)
            .map_or(0., |v| f32::from_bits(v.load(Relaxed)))
    }
    fn set(&self, i: usize, value: f32) -> Option<f32> {
        let value = self.entry().normalized(i, value)?;
        self.values.get(i)?.store(value.to_bits(), Relaxed);
        Some(value)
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

/// Cloned handles share the selected effect, parameters, editor size and meters.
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
    pub fn new(entry: &Entry) -> Self {
        Self(Arc::new(Shared {
            slots: PresetSlots::new(|| Bank::new(entry)),
            writer: Mutex::default(),
            cursor: AtomicRefCell::default(),
            feed: Arc::default(),
            rate: AtomicU64::new(0),
            layout: AtomicUsize::new(0),
            active_latency: AtomicU32::new(0),
            size: AtomicU64::new(EditorSize::default().pack()),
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
        self.publish(&mut writer, s, None);
    }
    fn publish(&self, writer: &mut PresetWriter, s: Snapshot, selection: Option<u64>) {
        // Publish the identifiers with the prepared effect. Sampling a second
        // counter after an exchange could give a block the next effect's events.
        let generation = self.generation().wrapping_add(1);
        let rate = f64::from_bits(self.0.rate.load(Relaxed));
        let prepared = (rate != 0.).then(|| {
            Prepared::new(
                s.entry,
                rate,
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
                word.store(x.to_bits(), Relaxed);
            }
            bank.index.store(s.entry.index(), Release);
            Ok::<_, std::convert::Infallible>(())
        });
        self.set_size(s.size);
    }

    /// Prepare for a fixed project clock, returning the current delay in frames.
    /// Unsupported rates leave an existing activation untouched.
    pub fn activate(&self, rate: f64, layout: Layout) -> Option<u32> {
        if !SAMPLE_RATES.contains(&rate) {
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
            .configured_latency(rate, |i| state.values[i]);
        self.0.active_latency.store(latency, Release);
        self.publish(&mut writer, state, Some(self.selection()));
        Some(latency)
    }
    /// Replace only the effect and its settings. Trim and bypass follow the instance.
    pub fn select(&self, entry: &'static Entry) {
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
    /// New activation, effect or restored session. Ordinary knob edits leave this alone.
    pub fn generation(&self) -> u64 {
        self.0.slots.latest().generation.load(Acquire)
    }
    /// Identity of a selection or restored state. Reconfiguring the same
    /// effect for another bus layout or sample rate keeps its controls valid.
    pub fn selection(&self) -> u64 {
        self.0.slots.latest().selection.load(Acquire)
    }
    /// A retained host control can only edit the selection that created it.
    pub fn set_for_selection(&self, selection: u64, index: usize, value: f32) -> bool {
        let bank = self.0.slots.latest();
        bank.selection.load(Acquire) == selection && bank.set(index, value).is_some()
    }
    /// Clock in Hz. Inactive instances display timings at 44.1 kHz.
    pub fn rate(&self) -> f64 {
        f64::from_bits(self.0.rate.load(Acquire)).max(44_100.)
    }
    /// Negotiated bus layout.
    pub fn layout(&self) -> Layout {
        match self.0.layout.load(Acquire) {
            1 => Layout::MonoToStereo,
            2 => Layout::Mono,
            _ => Layout::Stereo,
        }
    }
    /// Current delay in samples, including setup menus.
    pub fn latency(&self) -> u32 {
        let bank = self.0.slots.latest();
        bank.entry()
            .metadata
            .configured_latency(self.rate(), |i| bank.value(i))
    }
    /// Current control value or zero for an invalid ID.
    pub fn value(&self, index: usize) -> f32 {
        self.0.slots.latest().value(index)
    }
    /// Update one control without allocation. Returns false for an invalid or unused slot.
    pub fn set(&self, index: usize, value: f32) -> bool {
        self.0.slots.latest().set(index, value).is_some()
    }
    /// Last accepted host window size.
    pub fn size(&self) -> EditorSize {
        EditorSize::unpack(self.0.size.load(Relaxed))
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
