//! Smoke tests for trusted, locally packaged rsAirwindowsConsolidated binaries. No audio device or DAW.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Exercise the AUv2 C ABI")]
mod au;
#[expect(
    unsafe_code,
    reason = "Load the test CLAP library and lend a native window"
)]
mod clap;
#[cfg(target_os = "linux")]
mod gesture;
#[cfg(target_os = "linux")]
#[expect(
    unsafe_code,
    reason = "Exercise packaged LV2 state and X11 descriptors"
)]
mod lv2;
#[expect(unsafe_code, reason = "Exercise the VST3 module and COM interfaces")]
mod vst;

use airwindows_host_kit::Window;
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};

mod input;
mod reference;
use input::{N, RATES, samples};

// The parent must agree with the negotiated size in the host assertions.
fn parent_window() -> Result<Window> {
    Window::new(960, 600)
}

// The right side contains the input/output meters and the reported sample rate.
#[cfg(target_os = "linux")]
const REDRAW: (i16, i16, u16, u16) = (490, 0, 469, 600);

fn packages(debug: bool) -> std::io::Result<PathBuf> {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist");
    if debug {
        root.push("debug");
    }
    if cfg!(target_arch = "x86") {
        root.push("i686");
    }
    root.canonicalize()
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
            "x86" if cfg!(target_os = "linux") => "i686",
            arch => arch,
        };
        root.join(format!(
            "rsAirwindowsConsolidated.vst3/Contents/{arch}-{system}/rsAirwindowsConsolidated.{suffix}"
        ))
    }
}

#[cfg(windows)]
fn mapped(path: &Path) -> bool {
    // Probe the existing image without loading a new copy. The host uses
    // distinct filenames for CLAP and VST3, and opens just one at a time.
    let name = path.file_name().expect("packaged plug-in filename");
    libloading::os::windows::Library::open_already_loaded(name).is_ok()
}

fn desktop(root: &Path, gui: bool) -> Result<()> {
    let clap = native(root, "clap");
    let vst3 = native(root, "vst3");
    // A Windows editor can leave a window class or worker alive beyond
    // DLL unload. Exercise repeated module swaps on the same UI thread.
    let passes = if cfg!(windows) && gui { 4 } else { 1 };
    for pass in 1..=passes {
        eprintln!("Desktop pass {pass}/{passes}, loading CLAP");
        clap::check(&clap, gui)?;
        #[cfg(windows)]
        ensure!(!mapped(&clap), "CLAP library still loaded");
        eprintln!("Released CLAP, loading VST3");
        vst::check(&vst3, gui)?;
        #[cfg(windows)]
        ensure!(!mapped(&vst3), "VST3 library still loaded");
        eprintln!("Released VST3");
    }
    Ok(())
}

fn main() -> Result<()> {
    if std::env::args().skip(1).any(|arg| arg == "--i686") {
        ensure!(
            cfg!(all(target_arch = "x86", target_pointer_width = "32")),
            "expected a 32-bit x86 validation host"
        );
    }
    println!(
        "Testing {}-bit {} plug-ins",
        usize::BITS,
        std::env::consts::ARCH
    );
    let gui = std::env::args().skip(1).any(|arg| arg == "--gui");
    let root = packages(std::env::args().skip(1).any(|arg| arg == "--debug"))?;
    #[cfg(target_os = "macos")]
    airwindows_host_kit::DesktopBundles {
        name: "rsAirwindowsConsolidated",
        identifier: "rsAirwindows.Consolidated",
        number: env!("CARGO_PKG_VERSION_MAJOR"),
        au_subtype: "Z3OG",
        auv3_subtype: "Z3O3",
        factory: "rsAirwindowsConsolidatedFactory",
        controller: Some("RSAirwindowsConsolidatedViewController"),
    }
    .check(&root)?;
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
        .spawn(|| desktop(&packages(false)?, false))?
        .join()
        .expect("validation worker")
}
