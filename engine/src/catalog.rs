//! Effects compiled into this build of Consolidated.
//!
//! Every host uses this directory for selection, session restore and presets.
//! Persist the canonical name or metadata key. Positions only identify effects
//! within the running build. The optional `plus` feature appends entries from
//! rsAirwindowsPlus without changing the suite's order.

use airwindows_dsp::Descriptor;
pub use airwindows_manual::{Entry, GALACTIC};

#[cfg(feature = "plus")]
use airwindows_plus::MANUAL as EXTRAS;
#[cfg(not(feature = "plus"))]
const EXTRAS: &[Entry] = &[];

/// Every selectable effect in catalog order. Pass this iterator to
/// [airwindows_manual::Browser::results_in] and [airwindows_manual::Browser::neighbor_in].
pub fn entries() -> impl Iterator<Item = &'static Entry> {
    airwindows_manual::entries().chain(EXTRAS)
}

/// Resolve a transient position without searching or allocating on the audio thread.
#[must_use]
pub fn at(index: usize) -> Option<&'static Entry> {
    airwindows_manual::at(index)
        .or_else(|| EXTRAS.get(index.checked_sub(airwindows_manual::entries().len())?))
}

/// Match an exact canonical name with or without the `rs` prefix.
#[must_use]
pub fn find(name: &str) -> Option<&'static Entry> {
    entries().find(|entry| entry.metadata.matches_name(name))
}

pub(crate) fn linked(entry: &Entry) -> Option<&'static Entry> {
    at(entry.index()).filter(|page| page.metadata.key == entry.metadata.key)
}

/// Look up the processor behind a linked manual page. A page from a different
/// directory cannot bind to another processor at the same position.
#[must_use]
pub fn descriptor(entry: &Entry) -> Option<&'static Descriptor> {
    let processors = airwindows_processors::entries();
    #[cfg(feature = "plus")]
    let processors = processors.chain(airwindows_plus::entries());
    let mut linked = processors;
    linked
        .nth(entry.index())
        .map(|processor| processor.descriptor())
        .filter(|desc| desc.key == entry.metadata.key)
}
