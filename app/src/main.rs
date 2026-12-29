//! Standalone GPUI editor with device-independent offline WAV rendering.
#![cfg_attr(not(target_os = "linux"), forbid(unsafe_code))]
#![cfg_attr(windows, windows_subsystem = "windows")]
mod audio;
mod standalone;
mod wave;

use anyhow::{Context, Result, bail, ensure};
use rs_consolidated::catalog::{entries, find};
use rs_consolidated::{INPUT, OUTPUT, Parameters, Session};
use std::path::PathBuf;

const USAGE: &str = "rsAirwindowsConsolidated [--effect NAME] [input.wav]
rsAirwindowsConsolidated --list
rsAirwindowsConsolidated --version
rsAirwindowsConsolidated --render NAME input.wav output.wav [1=VALUE ...] [--tail SECONDS]
Values use the displayed units, with one-based slots, in or out.
Prefix a value with @ to use normalized travel. Output must be a new file.";

fn main() -> Result<()> {
    // Mesa's lavapipe can report a successful Vulkan present to a permanently
    // black X11 window. Let GPUI use hardware Vulkan or Mesa GL on X11. Respect
    // explicit driver choices. A plug-in must never change the DAW environment.
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some()
        && [
            "WAYLAND_DISPLAY",
            "VK_DRIVER_FILES",
            "VK_ICD_FILENAMES",
            "VK_LOADER_DRIVERS_SELECT",
            "VK_LOADER_DRIVERS_DISABLE",
            "GPUI_DEVICE_ID",
        ]
        .iter()
        .all(|name| std::env::var_os(name).is_none())
    {
        #[expect(
            unsafe_code,
            reason = "Linux driver selection before any threads start"
        )]
        // SAFETY: This is the standalone binary's single-threaded entry point,
        // before GPUI, audio, or any other worker thread starts.
        unsafe {
            std::env::set_var("VK_LOADER_DRIVERS_DISABLE", "lvp_icd*")
        };
    }
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let selection = |args: &mut std::iter::Skip<std::env::ArgsOs>| -> Result<Session> {
        let name = args.next().context(USAGE)?;
        let e = find(&name.to_string_lossy())
            .context("Unknown effect. Use --list to see the catalog.")?;
        Ok(Session::new(e))
    };
    match first.as_ref().and_then(|x| x.to_str()) {
        Some("--help" | "-h") => println!("{USAGE}"),
        Some("--version" | "-V") => println!(
            "{} {}",
            rs_consolidated_product::NAME,
            env!("CARGO_PKG_VERSION_MAJOR")
        ),
        Some("--list") => {
            for e in entries() {
                println!("{}\t{}\t{}", e.metadata.name, e.category, e.summary);
            }
        }
        Some("--render") => {
            let session = selection(&mut args)?;
            let source = PathBuf::from(args.next().context(USAGE)?);
            let dest = PathBuf::from(args.next().context(USAGE)?);
            let mut tail = 0.;
            while let Some(arg) = args.next() {
                if arg == "--tail" {
                    tail = args.next().context(USAGE)?.to_string_lossy().parse()?;
                    continue;
                }
                let arg = arg.to_string_lossy();
                let (key, text) = arg.split_once('=').context(USAGE)?;
                let i = match key {
                    "in" => INPUT,
                    "out" => OUTPUT,
                    _ => key
                        .parse::<usize>()?
                        .checked_sub(1)
                        .filter(|&i| i < session.entry().metadata.params.len())
                        .context("No such control")?,
                };
                let x = if let Some(raw) = text.strip_prefix('@') {
                    raw.parse()?
                } else {
                    session
                        .entry()
                        .parse(i, text)
                        .context("Unknown display value")?
                };
                ensure!(
                    (0.0..=1.0).contains(&x) && session.set(i, x),
                    "Control outside range"
                );
            }
            wave::render(&session, &source, &dest, tail)?;
        }
        Some("--effect") => {
            standalone::run(selection(&mut args)?, args.next().map(PathBuf::from), false)
        }
        Some("--check-ui") => standalone::run(Session::default(), None, true),
        Some(x) if x.starts_with('-') => bail!(USAGE),
        _ => standalone::run(
            rs_consolidated_editor::session(),
            first.map(PathBuf::from),
            false,
        ),
    }
    Ok(())
}
