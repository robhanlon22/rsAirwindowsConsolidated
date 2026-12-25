//! The effect directory and host identities. Browsing never instantiates a processor.
#![forbid(unsafe_code)]
mod browser;
use airwindows_dsp::Metadata;
pub use browser::{Browser, Collection, Direction, Order};

/// Display name of the one plug-in and the app.
pub const NAME: &str = "rsAirwindowsConsolidated";
/// Vendor shared across the suite.
pub const VENDOR: &str = airwindows_dsp::VENDOR;
/// Stable CLAP identity and base bundle ID.
pub const ID: &str = "rsAirwindows.Consolidated";
const IDENTITY: Metadata = Metadata::stereo("Consolidated", &[]);
/// Stable suite identity for the VST3 component.
pub const KEY: u64 = u64::from_be_bytes(IDENTITY.key);
/// AUv2 subtype in the suite namespace.
pub const AU_SUBTYPE: &str = match str::from_utf8(&IDENTITY.au_subtype()) {
    Ok(subtype) => subtype,
    Err(_) => panic!("ASCII subtype"),
};
/// Separate identity for the macOS app extension, following the rsMeter suffix.
pub const AUV3_SUBTYPE: &str = "Z3O3";
/// Manufacturer shared with rsAirwindows and rsMeter.
pub const AU_MANUFACTURER: &str = "rsAw";
/// Release version encoded as 0xMMMMmmpp for Audio Components.
pub const AU_VERSION: u32 = {
    let (Ok(major), Ok(minor), Ok(patch)) = (
        u16::from_str_radix(env!("CARGO_PKG_VERSION_MAJOR"), 10),
        u8::from_str_radix(env!("CARGO_PKG_VERSION_MINOR"), 10),
        u8::from_str_radix(env!("CARGO_PKG_VERSION_PATCH"), 10),
    ) else {
        panic!("Version exceeds the Audio Component version field")
    };
    let [hi, lo] = major.to_be_bytes();
    u32::from_be_bytes([hi, lo, minor, patch])
};

/// Effect metadata with its AirwinRegistry menu position and offline notes.
#[derive(Debug)]
#[non_exhaustive]
pub struct Entry {
    index: usize,
    /// Stable identity, controls and timing shared with the single-effect version.
    pub metadata: &'static Metadata,
    /// Rust module name in the pinned rsAirwindows source.
    pub module: &'static str,
    /// Name of the browser section.
    pub category: &'static str,
    order: u16,
    tags: u8,
    /// Suitable for a mono signal according to the original registry.
    pub mono: bool,
    /// A custom desk is available for this effect.
    pub console: bool,
    /// Short explanation from the suite directory.
    pub summary: &'static str,
    /// Listening exercise.
    pub guide: &'static str,
    /// How controls affect signal flow.
    pub signal_path: &'static str,
    /// Chris Johnson's Airwindopedia entry, empty when unavailable.
    pub article: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/entries.rs"));

impl Entry {
    /// Internal position for this build only. Store the metadata key in sessions.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }
    /// Belongs to an original named collection.
    pub fn belongs(&self, collection: Collection) -> bool {
        match collection {
            Collection::All => true,
            Collection::Recommended => self.tags & 2 != 0,
            Collection::Basic => self.tags & 1 != 0,
            Collection::Latest => self.tags & 4 != 0,
            Collection::Desks => self.console,
            Collection::Favorites => false,
        }
    }
}
/// Original factory effect.
pub const GALACTIC: &Entry = &ENTRIES[match usize::from_str_radix(env!("GALACTIC"), 10) {
    Ok(i) => i,
    Err(_) => panic!("missing factory effect"),
}];

/// All effects in suite order, including zero-control processors and full consoles.
pub fn entries() -> impl ExactSizeIterator<Item = &'static Entry> {
    ENTRIES.iter()
}
/// Resolve a transient in-memory catalog position.
pub fn at(index: usize) -> Option<&'static Entry> {
    ENTRIES.get(index)
}
/// Resolve a canonical name with or without its suite prefix.
pub fn find(name: &str) -> Option<&'static Entry> {
    entries().find(|e| e.metadata.matches_name(name))
}
