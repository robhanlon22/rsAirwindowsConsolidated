//! Repository checks and packaging without modifying plug-in search paths.
#![forbid(unsafe_code)]
#[cfg(target_os = "macos")]
mod macos;

use anyhow::{Context, Result, bail, ensure};
use rs_consolidated_product::NAME;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    App,
    Clap,
    Vst3,
    #[cfg(target_os = "linux")]
    Lv2,
    #[cfg(target_os = "macos")]
    Au,
}

impl Format {
    const ALL: &[Self] = &[
        Self::App,
        Self::Clap,
        Self::Vst3,
        #[cfg(target_os = "linux")]
        Self::Lv2,
        #[cfg(target_os = "macos")]
        Self::Au,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Clap => "clap",
            Self::Vst3 => "vst3",
            #[cfg(target_os = "linux")]
            Self::Lv2 => "lv2",
            #[cfg(target_os = "macos")]
            Self::Au => "au",
        }
    }

    fn binary(self) -> String {
        if self == Self::App {
            format!("{NAME}{}", env::consts::EXE_SUFFIX)
        } else {
            format!(
                "{}rs_consolidated_{}{}",
                env::consts::DLL_PREFIX,
                self.id(),
                env::consts::DLL_SUFFIX
            )
        }
    }
}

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
cargo xtask package [all|app|clap|vst3|au|lv2] [--debug]
cargo xtask verify [--gui]
RACK_DIR=/path/to/Rack-SDK cargo xtask package rack
RACK_DIR=/path/to/Rack-SDK cargo xtask verify rack";

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("workspace root")?;
    env::set_current_dir(root)?;
    let mut args = env::args().skip(1);
    let task = args.next();
    let args: Vec<_> = args.collect();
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
        Some("test") if args.is_empty() => test(root),
        Some("package") if args == ["rack"] => rack(root, false),
        Some("verify") if args == ["rack"] => rack(root, true),
        Some("package") => package(root, args),
        Some("verify") if args.is_empty() || args == ["--gui"] => run(cargo()
            .args(["run", "--locked", "-p", "rs-consolidated-validation", "--"])
            .args(args)),
        _ => bail!("{USAGE}"),
    }
}

fn test(_: &Path) -> Result<()> {
    if !cfg!(windows) {
        run(Command::new("python3").args(["-B", "validation/registry.py"]))?;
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

fn package(root: &Path, args: Vec<String>) -> Result<()> {
    let mut debug = false;
    let mut selected = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--debug" => debug = true,
            "all" => selected = Format::ALL.to_vec(),
            _ => {
                let Some(format) = Format::ALL.iter().find(|format| arg == format.id()) else {
                    bail!("unknown or unavailable format {arg}. {USAGE}");
                };
                if !selected.contains(format) {
                    selected.push(*format);
                }
            }
        }
    }
    if selected.is_empty() {
        selected.extend(Format::ALL);
    }
    let target = env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .context("target directory")?
        .join(if debug { "debug" } else { "release" });
    let dist = root.join(if debug { "dist/debug" } else { "dist" });
    let mut build = cargo();
    build.args(["build", "--locked"]);
    if !debug {
        build.arg("--release");
    }
    for format in &selected {
        build
            .arg("-p")
            .arg(format!("rs-consolidated-{}", format.id()));
    }
    #[cfg(target_os = "macos")]
    if selected.contains(&Format::App) {
        build.args(["-p", "rs-consolidated-auv3"]);
    }
    run(&mut build)?;
    fs::create_dir_all(&dist)?;
    for format in selected {
        let file = target.join(format.binary());
        #[cfg(target_os = "macos")]
        let artifact = macos::bundle(&file, &dist, format)?;
        #[cfg(not(target_os = "macos"))]
        let artifact = portable(&file, &dist, format)?;
        println!("{}", artifact.display());
    }
    copy(&root.join("INSTALL.txt"), dist.join("INSTALL.txt"))?;
    notices(&dist)
}

fn notices(dest: &Path) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in ["LICENSE", "THIRD_PARTY.md", "DEPENDENCIES.txt"] {
        copy(&root.join(name), dest.join(name))?;
    }
    Ok(())
}

fn copy(source: &Path, path: PathBuf) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    ensure!(
        !path.is_symlink(),
        "refusing to replace a symlink at {}",
        path.display()
    );
    fs::copy(source, &path)
        .with_context(|| format!("copying {} to {}", source.display(), path.display()))?;
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn portable(file: &Path, dist: &Path, format: Format) -> Result<PathBuf> {
    let target = match format {
        Format::App => dist.join(format.binary()),
        Format::Clap => dist.join(format!("{NAME}.clap")),
        #[cfg(target_os = "linux")]
        Format::Lv2 => {
            let bundle = dist.join(format!("{NAME}.lv2"));
            ensure!(!bundle.is_symlink(), "refusing LV2 bundle symlink");
            copy(file, bundle.join(format!("{NAME}.so")))?;
            for name in ["manifest.ttl", "plugin.ttl", "presets.ttl"] {
                ensure!(
                    !bundle.join(name).is_symlink(),
                    "refusing LV2 manifest symlink"
                );
            }
            let exporter = file.with_file_name("lv2_manifest");
            run(Command::new(exporter).arg(&bundle))?;
            return Ok(bundle);
        }
        Format::Vst3 => {
            let arch = match env::consts::ARCH {
                "aarch64" if cfg!(windows) => "arm64",
                "arm64ec" if cfg!(windows) => "arm64ec",
                "aarch64" => "aarch64",
                "x86_64" => "x86_64",
                other => bail!("unsupported VST3 architecture {other}"),
            };
            let (system, ext) = if cfg!(windows) {
                ("win", "vst3")
            } else {
                ("linux", "so")
            };
            dist.join(format!("{NAME}.vst3/Contents/{arch}-{system}/{NAME}.{ext}"))
        }
    };
    copy(file, target.clone())?;
    Ok(target)
}

// The SDK is needed only for the optional Rack module. Do not search user
// plug-in folders or run the SDK installer.
fn rack(root: &Path, verify: bool) -> Result<()> {
    ensure!(
        cfg!(any(target_os = "macos", target_os = "linux")),
        "build Rack on macOS or Linux"
    );
    let sdk = PathBuf::from(env::var_os("RACK_DIR").context("Set RACK_DIR to a Rack 2 SDK")?)
        .canonicalize()?;
    ensure!(
        sdk.join("plugin.mk").is_file(),
        "missing Rack SDK plugin.mk"
    );
    let library = env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .context("target directory")?
        .join("release/librs_consolidated_rack.a");
    let dir = root.join("rack");
    let dist = root.join("dist");
    let mut make = Command::new("make");
    make.current_dir(&dir)
        .env("RACK_DIR", sdk)
        .env("RUST_LIB", library)
        .env("COPYFILE_DISABLE", "1");
    if verify {
        let manifest = dir.join("dist").join(NAME).join("plugin.json");
        ensure!(
            fs::read_to_string(manifest)? == rack_manifest(),
            "Rack manifest does not match this release"
        );
        let staging = archive(&dir.join("dist"))?;
        let path = dist.join(staging.file_name().context("archive name")?);
        ensure!(
            fs::read(&path)? == fs::read(staging)?,
            "Rack archive differs from the staging copy"
        );
        return run(make.arg("verify"));
    }
    run(cargo().args([
        "build",
        "--locked",
        "--release",
        "-p",
        "rs-consolidated-rack",
    ]))?;
    // Rack's SDK reads plugin.json in this directory for both the module
    // metadata and the archive filename. Never rewrite a tracked manifest.
    let manifest = dir.join("plugin.json");
    ensure!(!manifest.is_symlink(), "refusing Rack manifest symlink");
    fs::write(manifest, rack_manifest())?;
    run(make.arg("dist"))?;
    let packed = archive(&dir.join("dist"))?;
    let path = dist.join(packed.file_name().context("archive name")?);
    copy(&packed, path.clone())?;
    println!("{}", path.display());
    Ok(())
}

// Rack 2 reserves the major component for SDK compatibility.
fn rack_manifest() -> String {
    include_str!("../../rack/plugin.json.in").replace("@RELEASE@", env!("CARGO_PKG_VERSION_MAJOR"))
}

fn archive(dir: &Path) -> Result<PathBuf> {
    let prefix = format!("{NAME}-2.{}.0-", env!("CARGO_PKG_VERSION_MAJOR"));
    let mut paths = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|p| p.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with(&prefix) && s.ends_with(".vcvplugin"))
        });
    let archive = paths.next().context("run cargo xtask package rack first")?;
    ensure!(
        paths.next().is_none(),
        "multiple Rack archives in {}",
        dir.display()
    );
    Ok(archive)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rack_keeps_its_sdk_major_and_the_release_number() {
        let manifest = super::rack_manifest();
        let release = env!("CARGO_PKG_VERSION_MAJOR");
        assert!(manifest.contains(&format!(r#""version": "2.{release}.0""#)));
        assert!(manifest.contains(r#""slug": "rsAirwindowsConsolidated""#));
        assert!(manifest.contains(r#""slug": "Consolidated""#));
    }
}
