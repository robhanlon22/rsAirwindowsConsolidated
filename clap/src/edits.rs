//! Deliver UI gestures to CLAP. Session already owns the new value, so
//! a delayed host flush must never overwrite a newly selected effect.
use airwindows_clap_core::Gestures;
use airwindows_panel::Edit;
use clack_plugin::prelude::OutputEvents;
use rs_consolidated::{COUNT, Session};

#[derive(Debug)]
pub(super) struct Edits {
    session: Session,
    gestures: Gestures,
}

impl Edits {
    pub(super) fn new(session: Session) -> Self {
        Self {
            session,
            gestures: Gestures::new(COUNT),
        }
    }

    pub(super) fn has_open_gesture(&self) -> bool {
        self.gestures.has_open_gesture()
    }

    pub(super) fn send(&self, edit: Edit) {
        let selection = self.session.selection();
        match edit {
            Edit::Begin(i) => self.gestures.begin(i, selection),
            Edit::Set(i, value) => self.gestures.set(i, value, selection),
            Edit::End(i) => self.gestures.end(i, selection),
            _ => {}
        }
    }

    pub(super) fn flush(&self, out: &mut OutputEvents<'_>) {
        self.gestures
            .flush_selected(out, || self.session.selection());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clack_plugin::events::{
        event_types::{ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent},
        io::EventBuffer,
    };
    use clack_plugin::prelude::ClapId;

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
        session.select(airwindows_manual::find("PurestGain").expect("gain"));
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
        session.select(airwindows_manual::GALACTIC);
        edits.flush(&mut events.as_output());
        assert!(!edits.has_open_gesture());
        edits.send(Edit::End(2));
        edits.flush(&mut events.as_output());
        assert_eq!(events.len(), 2);
        assert!(events[0].as_event::<ParamGestureBeginEvent>().is_some());
        assert!(events[1].as_event::<ParamGestureEndEvent>().is_some());
    }
}
