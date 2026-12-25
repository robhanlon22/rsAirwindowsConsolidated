//! Plug-in and bundle identities shared with the packager.
//!
//! The task runner can stamp a checkout without building a processor, window
//! or effect directory. The registry tests check these IDs against the suite.
#![forbid(unsafe_code)]

/// Display name of the plug-in and app.
pub const NAME: &str = "rsAirwindowsConsolidated";
/// Manufacturer displayed in host browsers.
pub const VENDOR: &str = "rsAirwindows";
/// Stable CLAP identity and base bundle ID.
pub const ID: &str = "rsAirwindows.Consolidated";
/// The suite key for Consolidated, used in its VST3 class identifier.
pub const KEY: u64 = 0xae56_af14_38fa_ce60;
/// Stable subtype for the Audio Unit component.
pub const AU_SUBTYPE: &str = "Z3OG";
/// Separate identity for the Audio Unit app extension.
pub const AUV3_SUBTYPE: &str = "Z3O3";
/// Manufacturer shared with the other suite Audio Units.
pub const AU_MANUFACTURER: &str = "rsAw";

/// The release number of this product. Unstamped checkouts report zero.
pub const RELEASE: &str = env!("CARGO_PKG_VERSION_MAJOR");

/// Audio Components store the release in the upper 16 bits. The version
/// inside a saved Audio Unit property list describes its schema separately.
pub const AU_VERSION: u32 = match u16::from_str_radix(RELEASE, 10) {
    Ok(n) => (n as u32) << 16,
    Err(_) => panic!("Release exceeds the Audio Component version field"),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_guide_and_audio_component_use_the_product_release() {
        assert_eq!(env!("CARGO_PKG_VERSION"), format!("{RELEASE}.0.0"));
        assert_eq!(AU_VERSION >> 16, RELEASE.parse::<u32>().expect("release"));
        assert_eq!(AU_VERSION & 0xffff, 0);
        assert_eq!(
            include_str!("../../INSTALL.txt").lines().next(),
            Some(format!("{NAME} {RELEASE}").as_str())
        );
    }
}
