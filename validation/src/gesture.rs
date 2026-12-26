//! First presses on a private Xvfb display, including focus loss on reopen.
use airwindows_panel::Edit;
use anyhow::{Result, ensure};
use std::cell::RefCell;

pub(super) fn enabled() -> bool {
    std::env::var("RSAIRWINDOWS_XVFB_DRAG").as_deref() == Ok("1")
}

// Galactic's Replace dial at the host's 960 × 600 test size.
pub(super) const REPLACE: (i16, i16) = (326, 218);
pub(super) const RAISED: (i16, i16) = (326, 186);

/// The host owns this log. The VST3 handler and LV2 controller append their
/// actual callbacks on the UI thread, independently of the plug-in session.
#[derive(Default)]
pub(super) struct Edits(RefCell<Vec<Edit>>);

impl Edits {
    pub(super) fn push(&self, edit: Edit) {
        self.0.borrow_mut().push(edit);
    }

    pub(super) fn progress(&self) -> (usize, bool) {
        let edits = self.0.borrow();
        (edits.len(), matches!(edits.last(), Some(Edit::End(_))))
    }

    pub(super) fn finish(&self, slot: usize) -> Result<f32> {
        let edits = self.0.take();
        let [
            Edit::Begin(first),
            changes @ ..,
            Edit::Set(last, value),
            Edit::End(end),
        ] = &edits[..]
        else {
            anyhow::bail!("incomplete host gesture {edits:?}");
        };
        ensure!(
            (*first, *last, *end) == (slot, slot, slot)
                && (0.0..=1.0).contains(value)
                && changes
                    .iter()
                    .all(|e| matches!(e, Edit::Set(i, v) if *i == slot && (0.0..=1.0).contains(v))),
            "unexpected host gesture {edits:?}"
        );
        Ok(*value)
    }
}
