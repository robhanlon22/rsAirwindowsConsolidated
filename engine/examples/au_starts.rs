//! Repackage the eight Airwindows AU starts as full Consolidated sessions.
//! Build sessions from normalized controls independently of the manual's property lists.
#![forbid(unsafe_code)]
#[path = "../../validation/src/au_presets.rs"]
mod au_presets;

use airwindows_manual::find;
use au_presets::STARTS;
use base64::prelude::{BASE64_STANDARD, Engine as _};
use rs_consolidated::Session;
use rs_consolidated_product::{AU_MANUFACTURER, AU_SUBTYPE, AUV3_SUBTYPE};
use std::{fs, io, path::Path};

fn fourcc(s: &str) -> u32 {
    u32::from_be_bytes(s.as_bytes().try_into().expect("four character code"))
}

// An extra download would otherwise bypass both native hosts.
fn check_files(directory: &Path) -> io::Result<()> {
    let mut expected: Vec<_> = STARTS
        .iter()
        .flat_map(|(name, _)| au_presets::paths(directory, name))
        .collect();
    let mut found = Vec::new();
    for folder in [directory, &directory.join("auv3")] {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "aupreset") {
                found.push(path);
            }
        }
    }
    expected.sort();
    found.sort();
    assert_eq!(
        found, expected,
        "Audio Unit downloads differ from the tested starts"
    );
    Ok(())
}

fn main() -> io::Result<()> {
    let check = std::env::args_os().any(|s| s == "--check");
    let directory = if check {
        let directory = au_presets::directory();
        check_files(&directory)?;
        directory
    } else {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/presets");
        fs::create_dir_all(directory.join("auv3"))?;
        directory
    };
    for (name, values) in STARTS {
        let entry = find(name).expect("known AU start");
        assert_eq!(entry.metadata.params.len(), values.len());
        let s = Session::new(entry);
        for (i, &v) in values.iter().enumerate() {
            assert!(s.set(i, v));
        }
        let payload = BASE64_STANDARD.encode(s.state());
        let [v2, v3] = au_presets::paths(&directory, name);
        for (subtype, path) in [(AU_SUBTYPE, v2), (AUV3_SUBTYPE, v3)] {
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>data</key>
    <data>{payload}</data>
    <key>manufacturer</key>
    <integer>{}</integer>
    <key>name</key>
    <string>{name} - Airwindows AU start</string>
    <key>subtype</key>
    <integer>{}</integer>
    <key>type</key>
    <integer>{}</integer>
    <key>version</key>
    <integer>0</integer>
</dict>
</plist>
"#,
                fourcc(AU_MANUFACTURER),
                fourcc(subtype),
                fourcc("aufx")
            );
            if check {
                let text = fs::read_to_string(&path)?;
                assert_eq!(text.replace("\r\n", "\n"), xml, "{name} {subtype}");
            } else {
                fs::write(path, xml)?;
            }
        }
    }
    println!(
        "{} Consolidated starts for both AUv2 and AUv3",
        STARTS.len()
    );
    Ok(())
}
