//! Stable LV2 identities and port numbering shared by the Linux module and Turtle exporter.
#![deny(unsafe_code)]

#[cfg(target_os = "linux")]
#[expect(unsafe_code, reason = "LV2 descriptors and host-owned data ports")]
mod plugin;
#[cfg(target_os = "linux")]
#[expect(unsafe_code, reason = "LV2 state callbacks and URID mapping")]
mod state;
#[cfg(target_os = "linux")]
#[expect(unsafe_code, reason = "LV2 X11 parent and UI callbacks")]
mod ui;

use std::ffi::CStr;

/// Plug-in URI. This is a separate identity from the JUCE plug-in.
pub const URI: &CStr = c"https://github.com/robhanlon22/rsAirwindowsConsolidated#lv2";
/// X11 editor URI.
pub const UI: &CStr = c"https://github.com/robhanlon22/rsAirwindowsConsolidated#x11";
/// Portable saved session.
pub const SESSION: &CStr = c"https://github.com/robhanlon22/rsAirwindowsConsolidated#session";
/// Canonical processor name used by factory presets.
pub const EFFECT: &CStr = c"https://github.com/robhanlon22/rsAirwindowsConsolidated#effect";
/// Stereo inputs and outputs precede the first normalized control.
pub const FIRST: usize = 4;
/// Delay in samples, reported through a control output.
pub const LATENCY: usize = FIRST + rs_consolidated::COUNT;
/// Every port is required.
pub const PORTS: usize = LATENCY + 1;
