//! The suite packages and signs each format with this product's identities.
use airwindows_packaging::macos::Desktop;
use rs_consolidated_product::{
    AU_MANUFACTURER, AU_SUBTYPE, AU_VERSION, AUV3_SUBTYPE, ID, NAME, RELEASE, VENDOR,
};

mod icon;

pub(super) const DESKTOP: Desktop<'static> = Desktop {
    name: NAME,
    icon: icon::ICON,
    vendor: VENDOR,
    identifier: ID,
    version: env!("CARGO_PKG_VERSION"),
    build: RELEASE,
    manufacturer: AU_MANUFACTURER,
    au_subtype: AU_SUBTYPE,
    auv3_subtype: AUV3_SUBTYPE,
    au_version: AU_VERSION,
    factory: "rsAirwindowsConsolidatedFactory",
    controller: "RSAirwindowsConsolidatedViewController",
    microphone: "rsAirwindowsConsolidated processes audio from your selected input when you enable monitoring.",
};
