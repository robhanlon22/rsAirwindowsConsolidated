//! macOS Audio Unit app extension entry point.
#[cfg(target_os = "macos")]
fn main() {
    rs_consolidated_auv3::register();
    airwindows_auv3_core::extension_main()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
