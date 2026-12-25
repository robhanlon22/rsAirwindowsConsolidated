//! Repackage the eight Airwindows AU starts as full Consolidated sessions.
//! Values are the normalized f32 payloads from rsAirwindows 0.10.1.
#![forbid(unsafe_code)]
use base64::prelude::{BASE64_STANDARD, Engine as _};
use rs_consolidated::Session;
use rs_consolidated_catalog::{AU_MANUFACTURER, AU_SUBTYPE, AUV3_SUBTYPE, find};
use std::{fs, io, path::Path};

const DUB: &[f32] = &[0.9, 0.665, 0.74, 1., 0.95, 0.745, 0.2, 0.2, 0.5, 1.];
const TAP: f32 = 0.189_655_17;
const STARTS: &[(&str, &[f32])] = &[
    ("Biquad", &[0., 0.793_674_05, 0.285_390_53, 1.]),
    ("DubCenter", DUB),
    ("DubSub", DUB),
    ("HighImpact", &[0., 1., 1.]),
    ("ResEQ", &[0., 0., 0., 0., 0., 0., 0., 0., 1.]),
    ("SingleEndedTriode", &[0., 0., 0., 1.]),
    ("TapeDelay", &[1., 0., 0.5, 0., 1., TAP]),
    ("TapeFat", &[1., TAP]),
];
fn fourcc(s: &str) -> u32 {
    u32::from_be_bytes(s.as_bytes().try_into().expect("four character code"))
}
fn main() -> io::Result<()> {
    let check = std::env::args_os().any(|s| s == "--check");
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../site/public/presets");
    if !check {
        fs::create_dir_all(directory.join("auv3"))?;
    }
    for &(name, values) in STARTS {
        let entry = find(name).expect("known AU start");
        assert_eq!(entry.metadata.params.len(), values.len());
        let s = Session::new(entry);
        for (i, &v) in values.iter().enumerate() {
            assert!(s.set(i, v));
        }
        let payload = BASE64_STANDARD.encode(s.state());
        for (subtype, path) in [
            (AU_SUBTYPE, directory.join(format!("rs{name}.aupreset"))),
            (
                AUV3_SUBTYPE,
                directory.join(format!("auv3/rs{name}-AUv3.aupreset")),
            ),
        ] {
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
                assert_eq!(
                    fs::read_to_string(path)?.replace("\r\n", "\n"),
                    xml,
                    "{name}"
                );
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
