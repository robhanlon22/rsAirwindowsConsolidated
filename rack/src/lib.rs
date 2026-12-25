//! VCV Rack's per-sample interface, polyphonic routing and modulated control bank.
//!
//! The SDK calls the C ABI in `abi`. No Rack SDK or display is needed to test
//! the processor. Only the final native module needs Rack's C++ classes.
#[expect(
    unsafe_code,
    reason = "Rack owns the module and frame pointers at the C ABI"
)]
mod abi;
mod routing;
#[cfg(test)]
mod tests;

use airwindows_dsp::{
    Effect,
    presets::{ActivePreset, PresetSlots, PresetWriter},
};
use atomic_refcell::AtomicRefCell;
use crossbeam_utils::atomic::AtomicCell;
use routing::{CABLES, Frame, Routing};
use rs_consolidated::{SAMPLE_RATES, SLOTS};
use rs_consolidated_catalog::Entry;
use std::sync::Mutex;

const MAX_BLOCK: usize = 64;

struct Voice {
    effect: Box<dyn Effect>,
    left: [f64; MAX_BLOCK],
    right: [f64; MAX_BLOCK],
}

struct Processor {
    voices: Vec<Voice>,
    routing: Routing,
    size: usize,
    position: usize,
    controls: usize,
    active: usize,
    rate: f64,
}

impl Processor {
    fn new(entry: &Entry, routing: Routing, size: usize, rate: f64) -> Option<Self> {
        if !SAMPLE_RATES.contains(&rate) || !matches!(size, 4 | 8 | 16 | 32 | 64) {
            return None;
        }
        let descriptor = airwindows_processors::entries()
            .nth(entry.index())?
            .descriptor();
        if descriptor.key != entry.metadata.key || descriptor.params.len() > SLOTS {
            return None;
        }
        let voices = (0..routing.capacity())
            .map(|_| Voice {
                effect: (descriptor.activate)(rate),
                left: [0.; MAX_BLOCK],
                right: [0.; MAX_BLOCK],
            })
            .collect();
        Some(Self {
            voices,
            routing,
            size,
            position: 0,
            controls: descriptor.params.len(),
            active: 0,
            rate,
        })
    }

    fn step(&mut self, frame: &mut Frame) {
        let count = self.routing.channels(&frame.inputs);
        self.routing.outputs(frame, count);
        if count < self.active {
            for voice in &mut self.voices[count..self.active] {
                voice.left.fill(0.);
                voice.right.fill(0.);
            }
        }
        self.active = count;
        let last = self.position + 1 == self.size;
        // At the block boundary the first processed sample is already available.
        // Each subsequent input overwrites the sample just returned, so a single
        // pair of buffers per voice gives the original N - 1 sample latency.
        let out = if last { 0 } else { self.position + 1 };
        for (i, voice) in self.voices[..count].iter_mut().enumerate() {
            let [l, r] = self.routing.read(frame, i);
            voice.left[self.position] = l;
            voice.right[self.position] = r;
            if last {
                let mut values = [0.; SLOTS];
                for (j, value) in values[..self.controls].iter_mut().enumerate() {
                    let mut v = frame.knobs[j];
                    if j < CABLES {
                        let cv = &frame.cv[j];
                        let voltage = cv.get(if cv.channels == 1 { 0 } else { i });
                        v = (f64::from(v) + f64::from(voltage) * 0.2 * f64::from(frame.atten[j]))
                            as f32;
                    }
                    *value = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
                }
                voice.effect.process_f32(
                    self.rate,
                    &values[..self.controls],
                    &mut voice.left[..self.size],
                    &mut voice.right[..self.size],
                );
            }
            self.routing
                .write(frame, i, [voice.left[out], voice.right[out]]);
        }
        self.position = out;
    }
}

// Replacing a large reverb can retire several megabytes per channel. Publish
// entire sets of voices together. Only control operations allocate or drop them.
type Slot = AtomicCell<Option<Box<Processor>>>;
const _: () = assert!(Slot::is_lock_free());

struct Module {
    slots: PresetSlots<Slot>,
    writer: Mutex<PresetWriter>,
    cursor: AtomicRefCell<ActivePreset>,
}
impl Module {
    fn new() -> Self {
        Self {
            slots: PresetSlots::new(|| Slot::new(None)),
            writer: Mutex::default(),
            cursor: AtomicRefCell::default(),
        }
    }
    fn prepare(&self, entry: &Entry, routing: Routing, size: usize, rate: f64) -> bool {
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = Processor::new(entry, routing, size, rate).map(Box::new);
        let valid = next.is_some();
        let Ok(()) = self.slots.publish(&mut writer, |slot| {
            slot.store(next);
            Ok::<_, std::convert::Infallible>(())
        });
        valid
    }
    fn process(&self, frame: &mut Frame) {
        let Ok(mut cursor) = self.cursor.try_borrow_mut() else {
            frame.clear();
            return;
        };
        let slot = self.slots.begin_block(&mut cursor);
        let Some(mut processor) = slot.take() else {
            frame.clear();
            return;
        };
        processor.step(frame);
        slot.store(Some(processor));
    }
}
