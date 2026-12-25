//! Deliver UI gestures to CLAP. Session already owns the new value, so
//! a delayed host flush must never overwrite a newly selected effect.
use airwindows_panel::Edit;
use clack_plugin::{
    events::event_types::{ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent},
    prelude::*,
};
use rs_consolidated::{COUNT, Session};
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

const BEGIN: u64 = 1 << 32;
const SET: u64 = 1 << 33;
const END: u64 = 1 << 34;
const VALUE: u64 = 0xffff_ffff;
// The high 29 bits travel with a batch through both pending and retry.
// Reactivating a processor keeps this tag. Selecting or restoring replaces it.
const SELECTION: u64 = !(BEGIN | SET | END | VALUE);

// Concatenate two ordered batches, coalescing a release followed by a
// fresh press into one gesture. If a begin reached the host, neither a
// second begin nor an end before the latest pending value can overtake it.
fn append(old: u64, new: u64) -> u64 {
    if new == 0 {
        return old;
    }
    if (old ^ new) & SELECTION != 0 {
        return new;
    }
    let boundary = old & END != 0 && new & BEGIN != 0;
    let edges = if boundary {
        (old & BEGIN) | (new & END)
    } else {
        (old | new) & (BEGIN | END)
    };
    let value = if new & SET != 0 { new } else { old };
    edges | (value & (SET | VALUE)) | (new & SELECTION)
}

#[derive(Debug, Default)]
struct Slot {
    pending: AtomicU64,
    retry: AtomicU64,
    // A Begin delivered to the host needs one End even across a restore.
    open: AtomicU64,
}

#[derive(Debug)]
pub(super) struct Edits {
    session: Session,
    slots: Box<[Slot]>,
}

impl Edits {
    pub(super) fn new(session: Session) -> Self {
        Self {
            session,
            slots: (0..COUNT).map(|_| Slot::default()).collect(),
        }
    }
    fn selection(&self) -> u64 {
        self.session.selection() << SELECTION.trailing_zeros()
    }

    pub(super) fn has_open_gesture(&self) -> bool {
        self.slots.iter().any(|slot| slot.open.load(Relaxed) != 0)
    }

    pub(super) fn send(&self, edit: Edit) {
        let (i, next) = match edit {
            Edit::Begin(i) => (i, BEGIN),
            Edit::Set(i, x) => (i, SET | u64::from(x.to_bits())),
            Edit::End(i) => (i, END),
            _ => return,
        };
        let next = next | self.selection();
        let _ = self.slots[i]
            .pending
            .try_update(Release, Relaxed, |bits| Some(append(bits, next)));
    }

    pub(super) fn flush(&self, out: &mut OutputEvents<'_>) {
        for (index, slot) in self.slots.iter().enumerate() {
            let event = slot.pending.swap(0, Acquire);
            let old = slot.retry.load(Relaxed);
            let mut open = slot.open.load(Relaxed);
            if event | old | open == 0 {
                continue;
            }
            let id = ClapId::new(index as u32);
            let selection = self.selection();
            let mut event = append(old, event);
            if event & SELECTION != selection {
                event = 0;
            }
            if open != 0 && open & SELECTION != selection {
                if out.try_push(ParamGestureEndEvent::new(0, id)).is_err() {
                    slot.retry.store(event, Relaxed);
                    continue;
                }
                open = 0;
            }
            // Retry only undelivered events, preserving the newest value.
            // The host may have room for just one event at a time.
            if event & BEGIN != 0 && out.try_push(ParamGestureBeginEvent::new(0, id)).is_ok() {
                event &= !BEGIN;
                open = BEGIN | selection;
            }
            if event & (BEGIN | SET) == SET {
                let value = f64::from(f32::from_bits(event as u32));
                if self.selection() != selection
                    || out
                        .try_push(ParamValueEvent::new(0, id, Pckn::match_all(), value))
                        .is_ok()
                {
                    event &= !(SET | VALUE);
                }
            }
            if event & (BEGIN | SET | END) == END
                && (open == 0 || out.try_push(ParamGestureEndEvent::new(0, id)).is_ok())
            {
                open = 0;
                event = 0;
            }
            if event & !SELECTION == 0 {
                event = 0;
            }
            slot.open.store(open, Relaxed);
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
        let edits = Edits::new(Session::default());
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
    fn a_selection_discards_unflushed_values_and_preserves_new_edits() {
        let session = rs_consolidated::Session::default();
        let edits = Edits::new(session.clone());
        let gesture = |x| {
            edits.send(Edit::Begin(0));
            edits.send(Edit::Set(0, x));
            edits.send(Edit::End(0));
        };
        gesture(0.8);
        session.select(rs_consolidated_catalog::find("PurestGain").expect("gain"));
        let mut events = EventBuffer::with_capacity(8);
        edits.flush(&mut events.as_output());
        assert!(events.is_empty());
        gesture(0.3);
        session.activate(96_000., rs_consolidated::Layout::Stereo);
        edits.flush(&mut events.as_output());
        assert_eq!(events.len(), 3);
        let value = events[1].as_event::<ParamValueEvent>().expect("new value");
        assert_eq!(value.value(), f64::from(0.3_f32));
    }

    #[test]
    fn document_recall_closes_a_delivered_begin_without_replaying_a_rejected_value() {
        let session = rs_consolidated::Session::default();
        let saved = session.state();
        let edits = Edits::new(session.clone());
        edits.send(Edit::Begin(0));
        edits.send(Edit::Set(0, 0.8));
        edits.send(Edit::End(0));
        let mut begin: Option<ParamGestureBeginEvent> = None;
        edits.flush(&mut OutputEvents::from_buffer(&mut begin));
        assert!(begin.is_some());
        session.restore(&saved).expect("restore same effect");
        // Refuse the old release as well. It must precede the new gesture.
        let mut full: Option<ParamValueEvent> = None;
        edits.flush(&mut OutputEvents::from_buffer(&mut full));
        assert!(full.is_none());
        edits.send(Edit::Begin(0));
        edits.send(Edit::Set(0, 0.2));
        edits.send(Edit::End(0));
        let mut events = EventBuffer::with_capacity(8);
        edits.flush(&mut events.as_output());
        assert_eq!(events.len(), 4);
        assert!(events[0].as_event::<ParamGestureEndEvent>().is_some());
        assert!(events[1].as_event::<ParamGestureBeginEvent>().is_some());
        let value = events[2].as_event::<ParamValueEvent>().expect("new value");
        assert_eq!(value.value(), f64::from(0.2_f32));
        assert!(events[3].as_event::<ParamGestureEndEvent>().is_some());
    }

    #[test]
    fn a_late_editor_release_does_not_close_a_cancelled_drag_twice() {
        let session = Session::default();
        let edits = Edits::new(session.clone());
        let mut events = EventBuffer::with_capacity(4);
        edits.send(Edit::Begin(2));
        edits.flush(&mut events.as_output());
        assert!(edits.has_open_gesture());
        edits.send(Edit::Set(2, 0.5));
        session.select(rs_consolidated_catalog::GALACTIC);
        edits.flush(&mut events.as_output());
        assert!(!edits.has_open_gesture());
        edits.send(Edit::End(2));
        edits.flush(&mut events.as_output());
        assert_eq!(events.len(), 2);
        assert!(events[0].as_event::<ParamGestureBeginEvent>().is_some());
        assert!(events[1].as_event::<ParamGestureEndEvent>().is_some());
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
