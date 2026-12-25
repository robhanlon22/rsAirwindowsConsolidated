//! Apple bundle metadata and ad-hoc signing for local builds.
use super::{Format, copy, notices, run};
use anyhow::{Context, Result, ensure};
use rs_consolidated_product::{
    AU_MANUFACTURER, AU_SUBTYPE, AU_VERSION, AUV3_SUBTYPE, NAME, VENDOR,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

pub(super) fn bundle(source: &Path, out: &Path, format: Format) -> Result<PathBuf> {
    let extension = if format == Format::Au {
        "component"
    } else {
        format.id()
    };
    let path = out.join(format!("{NAME}.{extension}"));
    ensure!(
        !path.is_symlink(),
        "refusing to replace a symlink at {}",
        path.display()
    );
    let contents = path.join("Contents");
    let resources = contents.join("Resources");
    copy(source, contents.join("MacOS").join(NAME))?;
    notices(&resources)?;
    let (kind, extra) = match format {
        Format::App => {
            app_extension(
                &source.with_file_name("rsAirwindowsConsolidatedAUv3"),
                &contents,
            )?;
            fs::write(resources.join("rsAirwindowsConsolidated.icns"), icon()?)?;
            ("APPL",r"
    <key>CFBundleIconFile</key><string>rsAirwindowsConsolidated.icns</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>rsAirwindowsConsolidated processes audio from your selected input when you enable monitoring.</string>".to_owned())
        }
        Format::Au => (
            "BNDL",
            audio_component(AU_SUBTYPE, "rsAirwindowsConsolidatedFactory"),
        ),
        Format::Clap | Format::Vst3 => ("BNDL", String::new()),
    };
    sign(&path, &metadata(NAME, format.id(), kind, &extra), None)?;
    Ok(path)
}

fn app_extension(source: &Path, contents: &Path) -> Result<()> {
    let path = contents.join("PlugIns/rsAirwindowsConsolidatedAUv3.appex");
    copy(
        source,
        path.join("Contents/MacOS/rsAirwindowsConsolidatedAUv3"),
    )?;
    let controller = "RSAirwindowsConsolidatedViewController";
    let component = audio_component(AUV3_SUBTYPE, controller);
    let extension = format!(
        r"
    <key>NSExtension</key>
    <dict>
        <key>NSExtensionPointIdentifier</key><string>com.apple.AudioUnit-UI</string>
        <key>NSExtensionPrincipalClass</key><string>{controller}</string>
        <key>NSExtensionAttributes</key>
        <dict>{component}
        </dict>
    </dict>"
    );
    let entitlements =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../auv3/rsAirwindowsConsolidated.entitlements");
    sign(
        &path,
        &metadata(
            "rsAirwindowsConsolidatedAUv3",
            "app.auv3",
            "XPC!",
            &extension,
        ),
        Some(&entitlements),
    )
}

fn sign(path: &Path, metadata: &str, entitlements: Option<&Path>) -> Result<()> {
    let plist = path.join("Contents/Info.plist");
    fs::write(&plist, metadata)?;
    run(Command::new("plutil").arg("-lint").arg(&plist))?;
    let mut sign = Command::new("codesign");
    sign.args(["--force", "--sign", "-", "--timestamp=none"]);
    if let Some(file) = entitlements {
        sign.arg("--entitlements").arg(file);
    }
    run(sign.arg(path))?;
    run(Command::new("codesign")
        .args(["--verify", "--strict", "--deep"])
        .arg(path))
}

fn audio_component(subtype: &str, factory: &str) -> String {
    format!(
        r"
    <key>AudioComponents</key>
    <array><dict>
        <key>type</key><string>aufx</string>
        <key>manufacturer</key><string>{AU_MANUFACTURER}</string>
        <key>subtype</key><string>{subtype}</string>
        <key>description</key><string>{NAME}</string>
        <key>name</key><string>{VENDOR}: {NAME}</string>
        <key>version</key><integer>{AU_VERSION}</integer>
        <key>factoryFunction</key><string>{factory}</string>
        <key>sandboxSafe</key><true/>
        <key>tags</key><array><string>Effects</string></array>
    </dict></array>"
    )
}

fn metadata(name: &str, id: &str, kind: &str, extra: &str) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let build = env!("CARGO_PKG_VERSION_MAJOR");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleName</key><string>{name}</string>
    <key>CFBundleExecutable</key><string>{name}</string>
    <key>CFBundleIdentifier</key><string>rsAirwindows.Consolidated.{id}</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundlePackageType</key><string>{kind}</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>CFBundleVersion</key><string>{build}</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>{extra}
</dict>
</plist>
"#
    )
}

// Reuse the editor's three strokes on the Dock. Each native size gets its own render.
fn icon() -> Result<Vec<u8>> {
    let mut bytes = b"icns\0\0\0\0".to_vec();
    for (code, size) in [
        (b"icp4", 16),
        (b"icp5", 32),
        (b"icp6", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
    ] {
        let mut pixels = Pixmap::new(size, size).context("allocating app icon")?;
        let scale = size as f32 / 64.;
        let mut paint = Paint::default();
        paint.set_color_rgba8(27, 31, 33, 255);
        let mut bg = PathBuilder::new();
        bg.move_to(18., 6.);
        bg.line_to(46., 6.);
        bg.cubic_to(54., 6., 58., 10., 58., 18.);
        bg.line_to(58., 46.);
        bg.cubic_to(58., 54., 54., 58., 46., 58.);
        bg.line_to(18., 58.);
        bg.cubic_to(10., 58., 6., 54., 6., 46.);
        bg.line_to(6., 18.);
        bg.cubic_to(6., 10., 10., 6., 18., 6.);
        bg.close();
        let transform = Transform::from_scale(scale, scale);
        pixels.fill_path(
            &bg.finish().context("icon face")?,
            &paint,
            FillRule::Winding,
            transform,
            None,
        );
        let mut strokes = PathBuilder::new();
        for x in [15.5, 24.5, 33.5] {
            strokes.move_to(x, 41.5);
            strokes.line_to(x + 10., 22.5);
            strokes.line_to(x + 15., 22.5);
            strokes.line_to(x + 5., 41.5);
            strokes.close();
        }
        paint.set_color_rgba8(255, 144, 61, 255);
        pixels.fill_path(
            &strokes.finish().context("icon mark")?,
            &paint,
            FillRule::Winding,
            transform,
            None,
        );
        let png = pixels.encode_png()?;
        bytes.extend(code);
        bytes.extend(((png.len() + 8) as u32).to_be_bytes());
        bytes.extend(png);
    }
    let len = bytes.len() as u32;
    bytes[4..8].copy_from_slice(&len.to_be_bytes());
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_and_audio_component_versions_match_the_release() {
        let release = env!("CARGO_PKG_VERSION");
        let build = env!("CARGO_PKG_VERSION_MAJOR");
        assert_eq!(release, format!("{build}.0.0"));
        let [hi, lo, minor, patch] = AU_VERSION.to_be_bytes();
        let major = u16::from_be_bytes([hi, lo]);
        assert_eq!(format!("{major}.{minor}.{patch}"), release);
        for (id, kind, name) in [
            ("app", "APPL", NAME),
            ("clap", "BNDL", NAME),
            ("vst3", "BNDL", NAME),
            ("au", "BNDL", NAME),
            ("app.auv3", "XPC!", "rsAirwindowsConsolidatedAUv3"),
        ] {
            let plist = metadata(name, id, kind, "");
            for (key, value) in [
                ("CFBundleShortVersionString", release.to_owned()),
                ("CFBundleVersion", build.to_owned()),
                (
                    "CFBundleIdentifier",
                    format!("rsAirwindows.Consolidated.{id}"),
                ),
                ("CFBundleExecutable", name.to_owned()),
            ] {
                assert!(plist.contains(&format!("<key>{key}</key><string>{value}</string>")));
            }
        }
        for (subtype, factory) in [
            (AU_SUBTYPE, "rsAirwindowsConsolidatedFactory"),
            (AUV3_SUBTYPE, "RSAirwindowsConsolidatedViewController"),
        ] {
            let component = audio_component(subtype, factory);
            assert!(component.contains(&format!(
                "<key>version</key><integer>{AU_VERSION}</integer>"
            )));
            assert!(component.contains(&format!("<key>subtype</key><string>{subtype}</string>")));
            assert!(component.contains(&format!(
                "<key>factoryFunction</key><string>{factory}</string>"
            )));
        }
    }
}
