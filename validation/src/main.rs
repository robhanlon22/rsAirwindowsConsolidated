//! Smoke tests for trusted, locally packaged rsAirwindowsConsolidated binaries. No audio device or DAW.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Exercise the AUv2 C ABI")]
mod au;
#[expect(
    unsafe_code,
    reason = "Load the test CLAP library and lend a native window"
)]
mod clap;
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Construct an AppKit test window")]
mod mac;
#[cfg(target_os = "macos")]
use mac::Window;
#[cfg(target_os = "linux")]
#[expect(
    unsafe_code,
    reason = "Exercise packaged LV2 state and X11 descriptors"
)]
mod lv2;
#[cfg(target_os = "linux")]
mod x11;
#[cfg(target_os = "linux")]
use x11::Window;
#[cfg(windows)]
#[expect(unsafe_code, reason = "Construct a Win32 test window")]
mod win;
#[cfg(windows)]
use win::Window;
#[expect(unsafe_code, reason = "Exercise the VST3 module and COM interfaces")]
mod vst;

use anyhow::Result;
use std::path::{Path, PathBuf};

mod input;
mod reference;
use input::{N, RATES, samples};

fn packages() -> std::io::Result<PathBuf> {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../dist")
        .canonicalize()
}

fn native(root: &Path, ext: &str) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        root.join(format!(
            "rsAirwindowsConsolidated.{ext}/Contents/MacOS/rsAirwindowsConsolidated"
        ))
    }
    #[cfg(not(target_os = "macos"))]
    {
        if ext == "clap" {
            return root.join("rsAirwindowsConsolidated.clap");
        }
        let (system, suffix) = if cfg!(windows) {
            ("win", "vst3")
        } else {
            ("linux", "so")
        };
        let arch = match std::env::consts::ARCH {
            "aarch64" if cfg!(windows) => "arm64",
            arch => arch,
        };
        root.join(format!(
            "rsAirwindowsConsolidated.vst3/Contents/{arch}-{system}/rsAirwindowsConsolidated.{suffix}"
        ))
    }
}

fn desktop(root: &Path, gui: bool) -> Result<()> {
    clap::check(&native(root, "clap"), gui)?;
    vst::check(&native(root, "vst3"), gui)
}

fn main() -> Result<()> {
    let gui = std::env::args().skip(1).any(|arg| arg == "--gui");
    let root = packages()?;
    desktop(&root, gui)?;
    #[cfg(target_os = "macos")]
    au::check(&native(&root, "component"), gui)?;
    #[cfg(target_os = "linux")]
    lv2::check(
        &root.join("rsAirwindowsConsolidated.lv2/rsAirwindowsConsolidated.so"),
        gui,
    )?;
    Ok(())
}

#[test]
#[ignore = "requires local CLAP and VST3 packages"]
fn desktop_checks_fit_a_one_mib_thread() -> Result<()> {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(|| desktop(&packages()?, false))?
        .join()
        .expect("validation worker")
}
