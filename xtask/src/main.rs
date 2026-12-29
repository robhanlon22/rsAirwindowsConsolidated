//! Repository checks and packaging without modifying plug-in search paths.
#![forbid(unsafe_code)]
#[cfg(target_os = "linux")]
mod lv2;
#[cfg(target_os = "macos")]
mod macos;

use airwindows_packaging::{archive, desktop, rack::Rack};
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

// xtask runs a separate Cargo process for each distribution and test host.
const FEATURES: &[&str] = if cfg!(feature = "plus") {
    &["plus"]
} else {
    &[]
};

const USAGE: &str =
    "Use cargo xtask-plus for packages and verification with the optional Plus effects.
cargo xtask check [--format]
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
    let target = desktop::target(task.as_deref(), &mut args);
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
            .run_with_features(root, command == "verify", FEATURES)?;
            Ok(())
        }
        Some("package") => Ok(desktop::package_with_features(
            root,
            target,
            &args,
            NAME,
            "rs-consolidated",
            FEATURES,
            #[cfg(target_os = "macos")]
            macos::DESKTOP,
        )?),
        Some("verify") => {
            let mut check = desktop::verification_with_features(
                root,
                target,
                "rs-consolidated-validation",
                &args,
                FEATURES,
            )?;
            #[cfg(target_os = "linux")]
            if let Some(dist) = check.lv2 {
                lv2::verify(&dist, target)?;
            }
            run(&mut check.host)
        }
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
        run(Command::new("python3").args([
            "-B",
            "-m",
            "unittest",
            "discover",
            "-s",
            ".agents/skills/airwindows-consolidated-sync/scripts",
        ]))?;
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
    // Check recall, browsing and offline rendering without Plus too.
    run(cargo().args([
        "test",
        "--locked",
        "-p",
        "rs-consolidated",
        "-p",
        "rs-consolidated-editor",
        "-p",
        "rs-consolidated-app",
        "--tests",
    ]))?;
    run(cargo().args(["test", "--locked", "--workspace", "--all-features"]))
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
