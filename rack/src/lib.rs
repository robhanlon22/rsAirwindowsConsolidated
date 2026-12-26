//! VCV Rack's per-sample interface, polyphonic routing and modulated control bank.
//!
//! The SDK calls the C ABI in `abi`. No Rack SDK or display is needed to test
//! the processor. Only the final native module needs Rack's C++ classes.
#[expect(
    unsafe_code,
    reason = "Rack owns the module and frame pointers at the C ABI"
)]
mod abi;
#[cfg(test)]
mod tests;

use airwindows_manual::Entry;
use airwindows_rack_core::{Engine, Processor, Routing};

const _: () = assert!(airwindows_rack_core::SLOTS == rs_consolidated::SLOTS);

// The panel selects a manual entry. Check that its index still identifies
// the matching processor before publishing the next set of voices.
fn prepare(engine: &Engine, entry: &Entry, routing: Routing, size: usize, rate: f64) -> bool {
    let processor = airwindows_processors::entries()
        .nth(entry.index())
        .map(|entry| entry.descriptor())
        .filter(|descriptor| descriptor.key == entry.metadata.key)
        .and_then(|descriptor| Processor::new(descriptor, routing, size, rate));
    let ready = processor.is_some();
    engine.set(processor);
    ready
}
