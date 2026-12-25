//! Deliver UI gestures to CLAP. Session already owns the new value, so
//! a delayed host flush must never overwrite a newly selected effect.
use airwindows_panel::Edit;
use clack_plugin::{
    events::event_types::{ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent},
    prelude::*,
};
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

const BEGIN: u64 = 1 << 32;
const SET: u64 = 1 << 33;
const END: u64 = 1 << 34;
const VALUE: u64 = 0xffff_ffff;

// Concatenate two ordered batches, coalescing a release followed by a
// fresh press into one gesture. If a begin reached the host, neither a
// second begin nor an end before the latest pending value can overtake it.
fn append(old: u64, new: u64) -> u64 {
    let boundary = old & END != 0 && new & BEGIN != 0;
    let edges = if boundary {
        (old & BEGIN) | (new & END)
    } else {
        (old | new) & (BEGIN | END)
    };
    let value = if new & SET != 0 { new } else { old };
    edges | (value & (SET | VALUE))
}

#[derive(Debug, Default)]
struct Slot {
    pending: AtomicU64,
    retry: AtomicU64,
}

#[derive(Debug)]
pub(super) struct Edits(Box<[Slot]>);

impl Edits {
    pub(super) fn new(count: usize) -> Self {
        Self((0..count).map(|_| Slot::default()).collect())
    }

    pub(super) fn send(&self, edit: Edit) {
        let (i, next) = match edit {
            Edit::Begin(i) => (i, BEGIN),
            Edit::Set(i, x) => (i, SET | u64::from(x.to_bits())),
            Edit::End(i) => (i, END),
            _ => return,
        };
        let _ = self.0[i]
            .pending
            .try_update(Release, Relaxed, |bits| Some(append(bits, next)));
    }

    pub(super) fn flush(&self, out: &mut OutputEvents<'_>) {
        for (index, slot) in self.0.iter().enumerate() {
            let event = slot.pending.swap(0, Acquire);
            let old = slot.retry.load(Relaxed);
            if event | old == 0 {
                continue;
            }
            let id = ClapId::new(index as u32);
            // Retry only undelivered events, preserving the newest value.
            // The host may have room for just one event at a time.
            let mut event = append(old, event);
            if event & BEGIN != 0 && out.try_push(ParamGestureBeginEvent::new(0, id)).is_ok() {
                event &= !BEGIN;
            }
            if event & (BEGIN | SET) == SET {
                let value = f64::from(f32::from_bits(event as u32));
                if out
                    .try_push(ParamValueEvent::new(0, id, Pckn::match_all(), value))
                    .is_ok()
                {
                    event &= !(SET | VALUE);
                }
            }
            if event & (BEGIN | SET | END) == END
                && out.try_push(ParamGestureEndEvent::new(0, id)).is_ok()
            {
                event = 0;
            }
            slot.retry.store(event, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clack_plugin::events::io::EventBuffer;

    #[test]
    fn retries_keep_one_matched_gesture_and_the_latest_value() {
        let edits = Edits::new(rs_consolidated::COUNT);
        let id = rs_consolidated::SLOTS - 1;
        let send = |x| {
            edits.send(Edit::Begin(id));
            edits.send(Edit::Set(id, x));
            edits.send(Edit::End(id));
        };
        send(0.8);
        // No space for the first begin. No stray end may precede it.
        let mut no_space: Option<ParamValueEvent> = None;
        edits.flush(&mut OutputEvents::from_buffer(&mut no_space));
        assert!(no_space.is_none());
        send(0.6);
        let mut begin: Option<ParamGestureBeginEvent> = None;
        edits.flush(&mut OutputEvents::from_buffer(&mut begin));
        assert!(begin.is_some());
        // A second gesture while the value and release are still queued.
        send(0.4);
        let mut value: Option<ParamValueEvent> = None;
        edits.flush(&mut OutputEvents::from_buffer(&mut value));
        let value = value.expect("value before end");
        assert_eq!(value.param_id(), Some(ClapId::new(id as u32)));
        assert_eq!(value.value(), f64::from(0.4_f32));
        // Host has now received the value but still owes us space for end.
        send(0.2);
        let mut events = EventBuffer::with_capacity(8);
        edits.flush(&mut events.as_output());
        assert_eq!(events.len(), 2);
        assert!(events[0].as_event::<ParamValueEvent>().is_some());
        assert!(events[1].as_event::<ParamGestureEndEvent>().is_some());
        events.clear();
        edits.flush(&mut events.as_output());
        assert!(events.is_empty());
    }

    #[test]
    fn a_drag_restarted_between_callbacks_has_no_duplicate_begin() {
        assert_eq!(append(END, BEGIN), 0);
        assert_eq!(append(BEGIN | END, BEGIN), BEGIN);
        assert_eq!(
            append(BEGIN | SET | 123 | END, BEGIN | END | SET | 45),
            BEGIN | SET | 45 | END
        );
    }
}
