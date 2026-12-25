//! Translate the AU linked list once. Expand ramps lazily so even a very
//! long automation gesture needs only one piece of state per control.
use objc2_audio_toolbox::{self as au, AURenderEventType as Kind};
use rs_consolidated::{BYPASS, Block, COUNT, MONO, Parameters};
use std::ffi::c_void;

const LIMIT: usize = 8192;

// AudioToolbox omits the union from its generated bindings. These fields
// follow AUAudioUnitImplementation.h. Never read parameter data from MIDI.
#[repr(C)]
struct Header {
    next: *const Header,
    time: i64,
    kind: Kind,
}
#[repr(C)]
struct Parameter {
    next: *const Header,
    time: i64,
    kind: Kind,
    reserved: [u8; 3],
    duration: u32,
    address: u64,
    value: f32,
}
const _: () = assert!(
    std::mem::offset_of!(Parameter, duration) == 20
        && std::mem::offset_of!(Parameter, address) == 24
        && std::mem::offset_of!(Parameter, value) == 32
        && size_of::<Parameter>() == 40
);

#[derive(Clone, Copy)]
struct Event {
    at: usize,
    index: usize,
    value: f32,
    duration: u32,
}

#[derive(Default, Clone, Copy)]
struct Ramp {
    from: f32,
    to: f32,
    duration: u32,
    // A zero-frame flush can arm a ramp without consuming its first sample.
    elapsed: Option<u32>,
}
struct Ramps {
    active: u64,
    slots: [Ramp; COUNT],
}

impl Default for Ramps {
    fn default() -> Self {
        Self {
            active: 0,
            slots: [Ramp::default(); COUNT],
        }
    }
}

pub(super) struct Automation {
    queue: Vec<Event>,
    ramps: Ramps,
    generation: u64,
}
impl Automation {
    pub(super) fn new() -> Self {
        Self {
            queue: Vec::with_capacity(LIMIT),
            ramps: Ramps::default(),
            generation: 0,
        }
    }
    pub(super) fn reset(&mut self) {
        self.ramps.active = 0;
        self.queue.clear();
    }
    /// The AU lends an aligned linked list of complete events until return.
    #[expect(
        unsafe_code,
        reason = "Read the tagged AU event union from the host's linked list"
    )]
    pub(super) unsafe fn load(
        &mut self,
        head: *const c_void,
        time: f64,
        frames: usize,
        block: &Block<'_>,
    ) -> Result<(), i32> {
        let generation = block.generation();
        if self.generation != generation {
            self.reset();
            self.generation = generation;
        }
        self.queue.clear();
        let entry = block.entry();
        let mut cursor = head.cast::<Header>();
        let mut count = 0;
        while !cursor.is_null() {
            count += 1;
            if count > LIMIT || !cursor.is_aligned() {
                return Err(au::kAudioUnitErr_InvalidParameterValue);
            }
            // SAFETY: Every event begins with a pointer, sample time and tag.
            let (next, sample, kind) = unsafe { ((*cursor).next, (*cursor).time, (*cursor).kind) };
            let parameter = cursor.cast::<Parameter>();
            cursor = next;
            if !matches!(kind, Kind::Parameter | Kind::ParameterRamp) {
                continue;
            }
            // SAFETY: The AU tag identifies the initialized parameter member.
            let (i, value, duration) = unsafe {
                (
                    (*parameter).address as usize,
                    (*parameter).value,
                    (*parameter).duration,
                )
            };
            if i >= COUNT || entry.metadata.setup_parameter() == Some(i) {
                continue;
            }
            let Some(value) = entry.normalized(i, value) else {
                continue;
            };
            let immediate = sample.saturating_sub(au::AUEventSampleTimeImmediate);
            let offset = if (0..4096).contains(&immediate) {
                immediate
            } else {
                sample.saturating_sub(time as i64)
            };
            let at = offset.max(0) as usize;
            if at >= frames.max(1) || self.queue.last().is_some_and(|e| e.at > at) {
                continue;
            }
            let duration = if kind == Kind::ParameterRamp
                && !matches!(i, MONO | BYPASS)
                && entry.metadata.menu(i).is_none()
            {
                duration
            } else {
                0
            };
            self.queue.push(Event {
                at,
                index: i,
                value,
                duration,
            });
        }
        Ok(())
    }

    pub(super) fn changes(
        &mut self,
        values: [f32; COUNT],
        frames: usize,
    ) -> impl Iterator<Item = (usize, usize, f32)> + '_ {
        let ramps = &mut self.ramps;
        let mut events = self.queue.as_slice();
        let mut values = values;
        let mut send = 0u64;
        let mut at = 0;
        let mut next = 0;
        std::iter::from_fn(move || {
            loop {
                if send != 0 {
                    let i = send.trailing_zeros() as usize;
                    send &= send - 1;
                    return Some((at, i, values[i]));
                }
                if ramps.active == 0 {
                    next = events.first()?.at
                }
                if next >= frames.max(1) {
                    return None;
                }
                at = next;
                next += 1;
                // Continue a previous ramp up to its endpoint. A scheduled event
                // at this offset can supersede it without an intermediate sample.
                let mut active = if frames == 0 { 0 } else { ramps.active };
                send = active;
                while active != 0 {
                    let i = active.trailing_zeros() as usize;
                    active &= active - 1;
                    let ramp = &mut ramps.slots[i];
                    let elapsed = ramp.elapsed.map_or(0, |n| n + 1);
                    ramp.elapsed = Some(elapsed);
                    if elapsed == ramp.duration {
                        values[i] = ramp.to;
                        ramps.active &= !(1 << i);
                    } else {
                        let t = f64::from(elapsed) / f64::from(ramp.duration);
                        values[i] =
                            (f64::from(ramp.from) * (1. - t) + f64::from(ramp.to) * t) as f32;
                    }
                }
                while let Some((&e, rest)) = events.split_first()
                    && e.at == at
                {
                    events = rest;
                    let i = e.index;
                    if e.duration == 0 {
                        values[i] = e.value;
                        ramps.active &= !(1 << i);
                        send |= 1 << i;
                    } else {
                        ramps.slots[i] = Ramp {
                            from: values[i],
                            to: e.value,
                            duration: e.duration,
                            elapsed: (frames != 0).then_some(0),
                        };
                        ramps.active |= 1 << i;
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_consolidated::{Layout, OUTPUT, Session};
    use rs_consolidated_catalog::find;
    use std::ptr;

    fn change(at: usize, duration: u32, value: f32) -> Event {
        Event {
            at,
            index: OUTPUT,
            value,
            duration,
        }
    }

    #[test]
    fn step_cancels_continuation_and_same_offset_uses_the_last_value() {
        let mut a = Automation::new();
        a.queue.push(change(1, 4, 1.));
        let first: Vec<_> = a.changes([0.; COUNT], 3).collect();
        assert_eq!(first, [(2, OUTPUT, 0.25)]);
        a.queue.clear();
        a.queue.extend([change(1, 0, 0.3), change(1, 0, 0.2)]);
        let second: Vec<_> = a.changes([0.25; COUNT], 5).collect();
        assert_eq!(second, [(0, OUTPUT, 0.5), (1, OUTPUT, 0.2)]);
        assert_eq!(a.ramps.active, 0);
    }

    #[test]
    fn flush_does_not_advance_a_ramp() {
        let mut a = Automation::new();
        a.queue.push(change(0, 2, 1.));
        assert!(a.changes([0.; COUNT], 0).next().is_none());
        a.queue.clear();
        assert_eq!(
            a.changes([0.; COUNT], 2).collect::<Vec<_>>(),
            [(0, OUTPUT, 0.), (1, OUTPUT, 0.5)]
        );
        assert!(a.changes([0.5; COUNT], 0).next().is_none());
        assert_eq!(
            a.changes([0.5; COUNT], 1).collect::<Vec<_>>(),
            [(0, OUTPUT, 1.)]
        );
    }

    #[test]
    #[expect(
        unsafe_code,
        reason = "Exercise borrowed, tagged audio events and an invalid cycle"
    )]
    fn immediate_offset_and_generation_are_bound_to_the_current_processor() {
        let s = Session::default();
        s.activate(48_000., Layout::Stereo).unwrap();
        let block = s.block().unwrap();
        let mut a = Automation::new();
        let mut event = Parameter {
            next: ptr::null(),
            time: au::AUEventSampleTimeImmediate + 3,
            kind: Kind::ParameterRamp,
            reserved: [0; 3],
            duration: 8,
            address: OUTPUT as u64,
            value: 1.,
        };
        let first = ptr::from_ref(&event).cast();
        // SAFETY: The single, initialized parameter lives through the load.
        unsafe { a.load(first, 27., 5, &block) }.unwrap();
        s.select(find("PurestGain").unwrap());
        assert_eq!(
            a.changes([0.; COUNT], 5).collect::<Vec<_>>(),
            [(4, OUTPUT, 0.125)]
        );
        drop(block);
        let block = s.block().unwrap();
        // SAFETY: A null head is an empty render event list.
        unsafe { a.load(ptr::null(), 32., 4, &block) }.unwrap();
        assert!(a.changes([0.; COUNT], 4).next().is_none());

        event.next = ptr::from_ref(&event).cast();
        // SAFETY: The cycle points back to initialized storage until the bounded load returns.
        let result = unsafe { a.load(ptr::from_ref(&event).cast(), 36., 4, &block) };
        assert_eq!(result, Err(au::kAudioUnitErr_InvalidParameterValue));
        assert_eq!(a.queue.len(), LIMIT);
    }
}
