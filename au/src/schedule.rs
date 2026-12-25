//! Immediate, sample-offset AU parameter events. No control advertises ramps.
use crate::{BUSY, Plugin, Status, guard};
use objc2_audio_toolbox as au;
use std::mem::MaybeUninit;

// The bindings omit AudioUnitParameterEvent. Match AUComponent.h including
// the 16-byte eventValues union. Only immediate events use offset and value.
// Their last eight bytes can be uninitialized.
#[repr(C)]
pub(super) struct Event {
    scope: u32,
    element: u32,
    id: u32,
    kind: au::AUParameterEventType,
    offset: u32,
    value: f32,
    unused: [MaybeUninit<u32>; 2],
}

const _: () = assert!(size_of::<Event>() == 32 && align_of::<Event>() == 4);

/// # Safety
/// An aligned non-null pointer must reference the host's array of count AU events
/// for the duration of this call.
#[expect(
    unsafe_code,
    reason = "read the host event array during the schedule call"
)]
pub(super) unsafe extern "C" fn parameters(unit: &Plugin, events: *const Event, count: u32) -> i32 {
    if count == 0 {
        return 0;
    }
    if events.is_null() || !events.is_aligned() {
        return au::kAudioUnitErr_InvalidParameter;
    }
    if count as usize > MAX_CHANGES {
        return BUSY;
    }
    guard(|| {
        // SAFETY: The host lends this contiguous event list for the call.
        let events = unsafe { std::slice::from_raw_parts(events, count as usize) };
        let max_frames = unit.setup.try_borrow().map_err(|_| BUSY)?.max_frames;
        let limit = max_frames;
        for event in events {
            let id = event.id as usize;
            if event.scope != au::kAudioUnitScope_Global
                || event.element != 0
                || !unit.parameter(id)
                || unit.session.entry().metadata.setup_parameter() == Some(id)
            {
                return Err(au::kAudioUnitErr_InvalidParameter);
            }
            if event.kind != au::AUParameterEventType::ParameterEvent_Immediate
                || event.offset >= limit
                || !event.value.is_finite()
            {
                return Err(au::kAudioUnitErr_InvalidParameterValue);
            }
        }
        // IDs and values are validated above. Use the same indexed scale
        // as AudioUnitSetParameter for immediate and deferred menu changes.
        unit.schedule.try_borrow_mut().map_err(|_| BUSY)?.push(
            unit,
            events.iter().map(|event| {
                let normalized = unit.normalized_parameter(event.id as usize, event.value);
                (
                    event.offset as usize,
                    event.id as usize,
                    normalized.unwrap_or_default(),
                )
            }),
        )
    })
}

// AU only advertises immediate events. Offset zero is visible to queries
// right away. Sorted pending points use a sequence number for ties.
const MAX_CHANGES: usize = 4096;
type Point = (usize, usize, f32);
pub(super) struct Queue {
    generation: u64,
    points: Vec<(usize, Point)>,
}
impl Default for Queue {
    fn default() -> Self {
        Self {
            generation: 0,
            points: Vec::with_capacity(MAX_CHANGES),
        }
    }
}
impl Queue {
    pub(super) fn clear(&mut self) {
        self.points.clear();
    }
    fn refresh(&mut self, generation: u64) {
        if self.generation != generation {
            self.generation = generation;
            self.clear();
        }
    }
    pub(super) fn push(
        &mut self,
        unit: &Plugin,
        events: impl ExactSizeIterator<Item = Point>,
    ) -> Status {
        self.refresh(unit.session.generation());
        if events.len() > MAX_CHANGES - self.points.len() {
            return Err(BUSY);
        }
        for event in events {
            if event.0 == 0 {
                unit.session.set(event.1, event.2);
            } else {
                self.points.push((self.points.len(), event));
            }
        }
        Ok(())
    }
    pub(super) fn take(&mut self, generation: u64) -> impl Iterator<Item = Point> + '_ {
        // An effect can be selected while the old callback is in progress.
        // Leave newer points queued until the matching block acquires them.
        let count = if self.generation == generation {
            self.points.len()
        } else {
            0
        };
        self.points
            .sort_unstable_by_key(|(seq, (offset, _, _))| (*offset, *seq));
        self.points.drain(..count).map(|(_, point)| point)
    }
}
