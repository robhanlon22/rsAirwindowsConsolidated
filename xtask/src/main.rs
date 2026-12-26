//! Repository checks and packaging without modifying plug-in search paths.
#![forbid(unsafe_code)]
#[cfg(target_os = "linux")]
mod lv2;
#[cfg(target_os = "macos")]
mod macos;

use airwindows_packaging::{Target, archive, desktop, rack::Rack};
use anyhow::{Context, Result, bail, ensure};
use rs_consolidated_product::{NAME, RELEASE};
use std::{env, path::Path, process::Command};

fn run(cmd: &mut Command) -> Result<()> {
    let result = cmd.status().with_context(|| format!("starting {cmd:?}"))?;
    ensure!(result.success(), "{cmd:?} exited with {result}");
    Ok(())
}

fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

const USAGE: &str = "cargo xtask check [--format]
cargo xtask test
cargo xtask release [--stamp|--publish]
cargo xtask package [all|app|clap|vst3|au|lv2] [--debug] [--i686]
cargo xtask verify [--debug] [--gui] [--i686] [--lv2-info]
cargo xtask archive [--i686]
RACK_DIR=/path/to/Rack-SDK cargo xtask package rack
RACK_DIR=/path/to/Rack-SDK cargo xtask verify rack";

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("workspace root")?;
    env::set_current_dir(root)?;
    let mut args = env::args().skip(1);
    let task = args.next();
    let mut args: Vec<_> = args.collect();
    let target = if matches!(task.as_deref(), Some("package" | "verify" | "archive"))
        && let Some(index) = args.iter().position(|arg| arg == "--i686")
    {
        args.remove(index);
        Target::I686
    } else {
        Target::Native
    };
    match task.as_deref() {
        None | Some("--help" | "-h") => {
            println!("{USAGE}");
            Ok(())
        }
        Some("check") if args.is_empty() || args == ["--format"] => {
            let mut fmt = cargo();
            fmt.args(["fmt", "--all"]);
            if args.is_empty() {
                fmt.arg("--check");
            }
            run(&mut fmt)?;
            run(cargo().args([
                "clippy",
                "--locked",
                "--workspace",
                "--all-targets",
                "--all-features",
                "--",
                "-D",
                "warnings",
            ]))
        }
        Some("release") => Ok(airwindows_build::Release::parse(&args)?.run(NAME)?),
        Some("test") if args.is_empty() => test(),
        Some(command @ ("package" | "verify")) if args == ["rack"] && !target.is_i686() => {
            Rack {
                name: NAME,
                package: "rs-consolidated-rack",
                version: RELEASE,
                manifest: &rack_manifest(),
            }
            .run(root, command == "verify")?;
            Ok(())
        }
        Some("package") => Ok(desktop::package(
            root,
            target,
            &args,
            NAME,
            "rs-consolidated",
            #[cfg(target_os = "macos")]
            macos::DESKTOP,
        )?),
        Some("verify") => verify(root, target, args),
        Some("archive") if args.is_empty() => {
            let zip = archive::desktop(
                &desktop::distribution(root, target, false),
                NAME,
                RELEASE,
                target,
                true,
            )?;
            println!("{}", zip.display());
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}

fn test() -> Result<()> {
    if !cfg!(windows) {
        run(cargo().args([
            "test",
            "--locked",
            "-p",
            "rs-consolidated",
            "--test",
            "registry",
            "registry_matches_upstream",
            "--",
            "--exact",
            "--ignored",
        ]))?;
        run(Command::new("python3").args(["-B", "validation/original.py"]))?;
    }
    run(cargo().args([
        "run",
        "--locked",
        "-p",
        "rs-consolidated",
        "--example",
        "au_starts",
        "--",
        "--check",
    ]))?;
    run(cargo().args(["test", "--locked", "--workspace", "--all-features"]))
}

fn verify(root: &Path, target: Target, mut args: Vec<String>) -> Result<()> {
    if let Some(index) = args.iter().position(|arg| arg == "--lv2-info") {
        args.remove(index);
        let dist = desktop::distribution(root, target, args.iter().any(|arg| arg == "--debug"));
        #[cfg(target_os = "linux")]
        lv2::verify(&dist, target)?;
        #[cfg(not(target_os = "linux"))]
        bail!(
            "LV2 discovery requires Linux (bundle directory {})",
            dist.display()
        );
    }
    ensure!(
        args.iter()
            .all(|s| matches!(s.as_str(), "--gui" | "--debug")),
        "{USAGE}"
    );
    let mut host = cargo();
    host.args(["run", "--locked", "-p", "rs-consolidated-validation"]);
    if let Some(triple) = target.triple()? {
        host.args(["--target", triple]);
    }
    host.arg("--").args(args);
    if target.is_i686() {
        host.arg("--i686");
    }
    run(&mut host)
}

// Rack 2 reserves the major component for SDK compatibility.
fn rack_manifest() -> String {
    include_str!("../../rack/plugin.json.in").replace("@RELEASE@", RELEASE)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rack_keeps_its_sdk_major_and_the_release_number() {
        let manifest = super::rack_manifest();
        let release = super::RELEASE;
        assert!(manifest.contains(&format!(r#""version": "2.{release}.0""#)));
        assert!(manifest.contains(r#""slug": "rsAirwindowsConsolidated""#));
        assert!(manifest.contains(r#""slug": "Consolidated""#));
    }
}
