//! Session compatibility across catalog revisions.
#[cfg(feature = "plus")]
use airwindows_dsp::Precision;
use rs_consolidated::{INPUT, Layout, OUTPUT, Session, UNITY};

const SPECTRAL_RUIN: u64 = 0x8210_30f2_ed7b_40d9;

// Keep keys, offsets and control counts independent of the live registry.
fn rsc1(key: u64, controls: &[f32], input: f32, output: f32) -> [u8; 188] {
    let mut bytes = [0; 188];
    bytes[..4].copy_from_slice(b"RSC1");
    bytes[4..12].copy_from_slice(&key.to_be_bytes());
    bytes[12..16].copy_from_slice(&(controls.len() as u32).to_le_bytes());
    bytes[16..20].copy_from_slice(&500_u32.to_le_bytes());
    bytes[20..24].copy_from_slice(&1200_u32.to_le_bytes());
    for (slot, value) in bytes[24..].as_chunks_mut::<4>().0.iter_mut().zip(controls) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
    bytes[172..176].copy_from_slice(&input.to_le_bytes());
    bytes[176..180].copy_from_slice(&output.to_le_bytes());
    bytes
}

#[test]
fn previously_saved_sessions_keep_their_controls_and_delay() {
    // Captured on v437 (e17b9b563) at 48 kHz with non-default settings.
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
        let bytes = rsc1(key, controls, 0.3125, 0.6875);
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

#[test]
fn spectral_ruin_recalls_restoration_only_with_plus_and_rejects_four_controls() {
    let bytes = rsc1(
        SPECTRAL_RUIN,
        &[1., 0.5, 0.75, 1., 0.625, 0.875],
        UNITY,
        UNITY,
    );
    let session = Session::default();
    let reject = |state: &[u8]| {
        let before = session.state();
        let generation = session.generation();
        assert!(session.restore(state).is_none());
        assert_eq!(session.state(), before);
        assert_eq!(session.generation(), generation);
    };
    if cfg!(feature = "plus") {
        session.restore(&bytes).unwrap();
        assert_eq!(session.entry().metadata.name, "SpectralRuin");
        assert_eq!(session.value(4), 0.625);
        assert_eq!(session.value(5), 0.875);
        assert_eq!(session.state(), bytes);
    } else {
        reject(&bytes);
    }

    let old = rsc1(SPECTRAL_RUIN, &[1., 0.5, 0., 1.], UNITY, UNITY);
    reject(&old);
}

#[cfg(feature = "plus")]
#[test]
fn spectral_ruin_at_zero_restore_recalls_the_driven_sound() {
    let bytes = rsc1(SPECTRAL_RUIN, &[1., 0.5, 0., 1., 0., 1.], UNITY, UNITY);
    let session = Session::default();
    session.restore(&bytes).unwrap();
    for precision in [Precision::Single, Precision::Double] {
        assert_eq!(session.activate(48_000., Layout::Stereo), Some(0));
        // A 375 Hz cosine starts at its peak. Drive multiplies sample zero by
        // 64. After 256 frames only the two bins at ±375 Hz contribute.
        let mut left: [f64; 257] =
            std::array::from_fn(|i| (std::f64::consts::TAU * i as f64 / 128.).cos() / 1024.);
        let mut right = left.map(|x| -x * 0.5);
        for (l, r) in left.chunks_mut(127).zip(right.chunks_mut(127)) {
            session.block().unwrap().render(precision, l, r, 0);
        }
        for (i, expected) in [(0, 64. / 1024.), (256, 2. / 256.)] {
            assert!((left[i] - expected).abs() < 1e-7, "{precision:?} L at {i}");
            assert!(
                (right[i] + expected * 0.5).abs() < 1e-7,
                "{precision:?} R at {i}"
            );
        }
    }
}

#[test]
fn plus_v8_settings_recall_only_in_a_build_with_the_effects() {
    let session = Session::default();
    session.activate(48_000., Layout::Stereo).unwrap();
    for (name, key, controls) in [
        (
            "Spit",
            0xddcd_ee2c_1f91_19b1,
            &[0.75, 0.5, 0.625, 0., 1.][..],
        ),
        (
            "Friction",
            0xd59d_2dad_9280_8be1,
            &[1., 0.25, 0.375, 0.75, 1.],
        ),
        ("Beating", 0x6c26_3bdf_868c_a7e5, &[0.875, 0.625, 0.25, 1.]),
        (
            "Fray",
            0xae40_d48b_d990_3235,
            &[0.125, 0.875, 0.75, 0.625, 0.5],
        ),
        (
            "Afterimage",
            0x1927_51e5_ab98_36bc,
            &[0.625, 0.375, 0.875, 1., 0.75],
        ),
    ] {
        let bytes = rsc1(key, controls, UNITY, UNITY);
        let before = session.state();
        if cfg!(feature = "plus") {
            session.restore(&bytes).expect("Plus v8 settings");
            assert_eq!(session.entry().metadata.name, name);
            assert_eq!(session.latency(), 0);
            assert_eq!(session.state(), bytes);
        } else {
            assert!(session.restore(&bytes).is_none(), "{name}");
            assert_eq!(session.state(), before);
        }
    }
}
