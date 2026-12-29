//! Session compatibility across catalog revisions.
use rs_consolidated::{INPUT, Layout, OUTPUT, Session};

// Captured on v437 (e17b9b563) at 48 kHz with non-default settings. Keep
// these keys, offsets and control counts independent of the live registry.
fn v437(key: u64, controls: &[f32]) -> [u8; 188] {
    let mut bytes = [0; 188];
    bytes[..4].copy_from_slice(b"RSC1");
    bytes[4..12].copy_from_slice(&key.to_be_bytes());
    bytes[12..16].copy_from_slice(&(controls.len() as u32).to_le_bytes());
    bytes[16..20].copy_from_slice(&500_u32.to_le_bytes());
    bytes[20..24].copy_from_slice(&1200_u32.to_le_bytes());
    for (slot, value) in bytes[24..].as_chunks_mut::<4>().0.iter_mut().zip(controls) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    bytes[172..176].copy_from_slice(&0.3125_f32.to_le_bytes());
    bytes[176..180].copy_from_slice(&0.6875_f32.to_le_bytes());
    bytes
}

#[test]
fn previously_saved_sessions_keep_their_controls_and_delay() {
    let session = Session::default();
    session.activate(48_000., Layout::Stereo).unwrap();
    for (name, key, controls, delay) in [
        ("PurestGain", 0xa593_381b_5edf_5069, &[0.875, 0.625][..], 0),
        ("ClipOnly3Mod", 0x313f_2db7_4d2e_e854, &[0.875], 2),
        (
            "Madoggy",
            0x9a9c_15de_bdbd_7369,
            &[0.875, 0.625, 1., 0.],
            84,
        ),
        ("Slew4Mod", 0x92d5_f78a_cc76_bf60, &[0.875], 94),
    ] {
        let bytes = v437(key, controls);
        if name != "PurestGain" && !cfg!(feature = "plus") {
            let previous = session.state();
            let generation = session.generation();
            assert!(session.restore(&bytes).is_none(), "{name}");
            assert_eq!(session.state(), previous);
            assert_eq!(session.generation(), generation);
            continue;
        }
        session.restore(&bytes).expect("saved effect");
        assert_eq!(session.entry().metadata.name, name);
        assert_eq!(session.value(INPUT), 0.3125);
        assert_eq!(session.value(OUTPUT), 0.6875);
        assert_eq!(session.latency(), delay);
        assert_eq!(session.state(), bytes);
    }
}
