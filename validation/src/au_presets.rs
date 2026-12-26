//! Reference controls and download paths for the two Audio Unit hosts and session generator.
use std::path::{Path, PathBuf};

const DUB: &[f32] = &[0.9, 0.665, 0.74, 1., 0.95, 0.745, 0.2, 0.2, 0.5, 1.];
const TAP: f32 = 0.189_655_17;
pub(crate) const STARTS: [(&str, &[f32]); 8] = [
    ("Biquad", &[0., 0.793_674_05, 0.285_390_53, 1.]),
    ("DubCenter", DUB),
    ("DubSub", DUB),
    ("HighImpact", &[0., 1., 1.]),
    ("ResEQ", &[0., 0., 0., 0., 0., 0., 0., 0., 1.]),
    ("SingleEndedTriode", &[0., 0., 0., 1.]),
    ("TapeDelay", &[1., 0., 0.5, 0., 1., TAP]),
    ("TapeFat", &[1., TAP]),
];

pub(crate) fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/manual/presets")
}

/// The same effect has separate AUv2 and AUv3 component subtypes.
pub(crate) fn paths(directory: &Path, name: &str) -> [PathBuf; 2] {
    [
        directory.join(format!("rs{name}.aupreset")),
        directory.join(format!("auv3/rs{name}-AUv3.aupreset")),
    ]
}
