//! Effects compiled into this build of Consolidated.
//!
//! Every host uses this directory for selection, session restore and presets.
//! Persist the canonical name or metadata key. Positions only identify effects
//! within the running build.

use airwindows_dsp::Descriptor;
pub use airwindows_manual::{Entry, GALACTIC, at, entries, find};

/// Look up the processor behind a linked manual page. A page from a different
/// directory cannot bind to another processor at the same position.
#[must_use]
pub fn descriptor(entry: &Entry) -> Option<&'static Descriptor> {
    airwindows_processors::entries()
        .nth(entry.index())
        .map(|processor| processor.descriptor())
        .filter(|desc| desc.key == entry.metadata.key)
}
