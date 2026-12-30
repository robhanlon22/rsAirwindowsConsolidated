//! Characterization of AWConsolidatedProcessor, plus whole-catalog checks.
use airwindows_dsp::Precision;
use rs_consolidated::catalog::{entries, find};
use rs_consolidated::{
    BYPASS, INPUT, Layout, MONO, OUTPUT, Parameters, SLOTS, Session, UNITY, gain,
};

#[test]
fn default_dimensions_are_a_preference_only_after_resize_or_recall() {
    use rs_consolidated::EditorSize;
    let session = Session::default();
    let original = session.state();
    session.activate(48_000., Layout::Stereo).unwrap();
    session.select(find("PurestGain").unwrap());
    assert_eq!(session.saved_size(), None);
    assert_eq!(session.size(), EditorSize::default());
    session.set_size(EditorSize::default());
    assert_eq!(session.saved_size(), Some(EditorSize::default()));
    let recalled = Session::default();
    recalled.restore(&original).unwrap();
    assert_eq!(recalled.saved_size(), Some(EditorSize::default()));
    assert_eq!(recalled.state(), original);
}

#[test]
fn factory_selection_and_levels_follow_the_original_processor() {
    let session = Session::default();
    assert_eq!(session.entry().metadata.name, "Galactic");
    assert_eq!(session.value(0), 0.5);
    assert_eq!(session.value(3), 1.);
    for i in [INPUT, OUTPUT] {
        assert_eq!(session.value(i), UNITY);
    }
    assert_eq!(gain(UNITY), 1.);
    assert_eq!(gain(0.), 0.);
    assert!((gain(1.) - 7.943282347242815).abs() < 1e-13);
    assert!((gain(0.5) - 0.9929102934053519).abs() < 1e-13);
    session.set(INPUT, 0.6);
    session.set(BYPASS, 1.);
    session.select(find("PurestGain").unwrap());
    assert_eq!(session.value(INPUT), 0.6);
    assert_eq!(session.value(BYPASS), 1.);
    assert_eq!(session.value(1), 1.);
    assert_eq!(session.value(3), 0.);
    assert_eq!(session.entry().parse(0, "-6 dB"), Some(0.425));
}

#[test]
fn saved_effect_control_count_and_window_are_validated_before_publication() {
    let s = Session::default();
    s.select(find("ConsoleXPre").unwrap());
    s.set(SLOTS - 1, 0.876);
    s.set(INPUT, 0.23);
    s.set(MONO, 1.);
    s.set(BYPASS, 1.);
    let bytes = s.state();
    let other = Session::default();
    let start = other.state();
    for offset in [0, 4, 12, 16, 20, 24] {
        let mut bad = bytes;
        bad[offset..offset + 4].fill(255);
        assert!(other.restore(&bad).is_none(), "{offset}");
        assert_eq!(other.state(), start);
    }
    for n in 0..bytes.len() {
        assert!(other.restore(&bytes[..n]).is_none());
    }
    other.restore(&bytes).unwrap();
    assert_eq!(other.state(), bytes);
    assert_eq!(other.value(36), 0.876);
    assert_eq!(other.value(MONO), 1.);
}

#[test]
fn replacing_a_processor_while_rendering_waits_for_the_next_block() {
    let s = Session::default();
    s.activate(48_000., Layout::Stereo).unwrap();
    let mut current = s.block().unwrap();
    let initial = current.generation();
    assert!(s.block().is_none());
    for name in ["Galactic2", "ConsoleR", "PurestGain", "BitShiftGain"] {
        s.select(find(name).unwrap());
        assert_eq!(s.entry().metadata.name, name);
        assert_eq!(current.entry().metadata.name, "Galactic");
        assert_eq!(current.generation(), initial);
        assert_ne!(current.generation(), s.generation());
    }
    current.set(0, 0.75);
    assert_eq!(s.value(0), 0.5);
    drop(current);
    let mut next = s.block().unwrap();
    assert_eq!(next.entry().metadata.name, "BitShiftGain");
    assert_eq!(next.generation(), s.generation());
    let mut l = [0.25; 64];
    let mut r = [-0.5; 64];
    next.render(Precision::Double, &mut l, &mut r, 0);
    assert_eq!(l, [0.25; 64]);
    assert_eq!(r, [-0.5; 64]);
}

#[test]
fn rendering_and_hot_swap_use_no_heap_and_match_native_kernels() {
    let s = Session::default();
    for rate in [44_100., 48_000., 96_000., 192_000.] {
        s.activate(rate, Layout::Stereo).unwrap();
        for e in entries() {
            s.select(e);
            let processor = airwindows_processors::find(e.metadata.name);
            #[cfg(feature = "plus")]
            let processor = processor.or_else(|| airwindows_plus::find(e.metadata.name));
            let d = processor.expect("named processor").descriptor();
            assert_eq!(e.metadata.key, d.key);
            let mut reference = (d.activate)(rate);
            let p: Vec<_> = d.params.iter().map(|p| p.default).collect();
            assert_eq!(s.latency(), d.latency_at(rate), "{}", d.name);
            for prec in [Precision::Double, Precision::Single] {
                let mut l: [f64; 63] =
                    std::array::from_fn(|i| ((i as f64 + 1.) * 0.331).sin() * 0.2);
                let mut r = l.map(|x| -0.6 * x);
                let (mut a, mut b) = (l, r);
                if prec.is_single() {
                    reference.process_f32(rate, &p, &mut a, &mut b);
                } else {
                    reference.process(rate, &p, &mut a, &mut b);
                }
                let alloc = allocation_counter::measure(|| {
                    let mut block = s.block().unwrap();
                    block.render(prec, &mut l, &mut r, 0);
                });
                assert_eq!(alloc.count_total, 0, "{} {rate} {prec:?}", d.name);
                assert_eq!(alloc.count_current, 0, "{} {rate} {prec:?}", d.name);
                assert_eq!(l, a, "{} {rate} {prec:?}", d.name);
                assert_eq!(r, b, "{} {rate} {prec:?}", d.name);
                assert!(l.into_iter().chain(r).all(f64::is_finite));
            }
        }
    }
}

#[test]
fn automation_is_sample_accurate_grouped_and_bounded() {
    let s = Session::new(find("PurestGain").unwrap());
    s.activate(48_000., Layout::Stereo).unwrap();
    s.set(OUTPUT, 0.);
    let mut block = s.block().unwrap();
    let mut l = [0.25; 16];
    let mut r = [-0.25; 16];
    let report = allocation_counter::measure(|| {
        block.automate(
            Precision::Double,
            &mut l,
            &mut r,
            [
                (0, BYPASS, 1.),
                (0, BYPASS, 0.),
                (1, usize::MAX, 0.),
                (4, BYPASS, 1.),
                (2, BYPASS, 0.),
                (8, BYPASS, 0.),
                (9, BYPASS, f32::NAN),
                (16, BYPASS, 1.),
            ],
        );
    });
    assert_eq!(report.count_total, 0);
    assert_eq!(&l[4..8], &[0.25; 4]);
    assert_eq!(&r[4..8], &[-0.25; 4]);
    assert!(l[..4].iter().chain(&l[8..]).all(|x| *x == 0.));
    assert_eq!(block.value(BYPASS), 0.);
    block.automate(Precision::Double, &mut [], &mut [], [(51, INPUT, 0.7)]);
    assert_eq!(s.value(INPUT), 0.7);
}

#[test]
fn frozen_compensation_passes_dry_at_the_old_delay_until_reactivation() {
    let s = Session::default();
    let delay = s.activate(48_000., Layout::Stereo).unwrap() as usize;
    assert!(delay > 0);
    let replacement = entries()
        .find(|e| e.metadata.max_latency_at(48_000.) == 0)
        .unwrap();
    s.select(replacement);
    let mut l = vec![0.; delay + 2];
    l[0] = 0.5;
    let mut r = l.clone();
    {
        let mut b = s.block().unwrap();
        b.hold_latency();
        b.render(Precision::Double, &mut l, &mut r, 0);
    }
    assert_eq!(l[delay], 0.5);
    assert!(l[..delay].iter().all(|x| *x == 0.));
    assert_eq!(l, r);
    assert_eq!(s.activate(48_000., Layout::Stereo), Some(0));
}

#[test]
fn unsupported_clocks_leave_the_live_processor_and_its_history_alone() {
    let session = Session::default();
    let clock = 47_952.048;
    let delay = session.activate(clock, Layout::Stereo).unwrap();
    let generation = session.generation();
    for rate in [
        0.,
        8_000.,
        44_099.999,
        192_000.1,
        768_000.,
        f64::NAN,
        f64::INFINITY,
    ] {
        assert_eq!(session.activate(rate, Layout::Mono), None);
        assert_eq!(session.generation(), generation);
        assert_eq!(session.rate(), clock);
        assert_eq!(session.latency(), delay);
        assert_eq!(session.layout(), Layout::Stereo);
    }
    assert!(session.block().is_some());
}

#[test]
fn retained_controls_survive_reconfiguration_but_not_preset_or_document_changes() {
    let session = Session::default();
    let selection = session.selection();
    for layout in [Layout::Stereo, Layout::MonoToStereo, Layout::Mono] {
        session.activate(96_000., layout).unwrap();
        assert!(session.set_for_selection(selection, 0, 0.67));
        assert_eq!(session.value(0), 0.67);
    }
    let saved = session.state();
    session.select(find("PurestGain").unwrap());
    assert!(!session.set_for_selection(selection, 0, 0.3));
    session.restore(&saved).unwrap();
    assert!(!session.set_for_selection(selection, 0, 0.3));
    assert_eq!(session.state(), saved);
    assert!(session.set_for_selection(session.selection(), 0, 0.3));
}

#[test]
fn x3_tape_lamp_tracks_drive_before_the_muted_fader() {
    for name in ["ConsoleX3", "ConsoleX3Mono"] {
        for precision in [Precision::Single, Precision::Double] {
            let entry = find(name).unwrap();
            let session = Session::new(entry);
            session.activate(96_000., Layout::Stereo).unwrap();
            let mut reader = session.panel().reader;
            let fader = entry.metadata.params.len() - 1;
            session.set(fader, 0.);
            let mut level = |drive, input| {
                session.set(15, drive);
                let mut reading = None;
                for _ in 0..3 {
                    let mut left = [input; 4096];
                    let mut right = [input; 4096];
                    session
                        .block()
                        .unwrap()
                        .render(precision, &mut left, &mut right, 0);
                    reader.drain(|value| reading = Some(value.lights[2]));
                }
                reading.expect("tape meter")
            };
            assert_eq!(level(0., 0.125), 0.);
            assert_eq!(level(0.5, 0.), 0.);
            let quiet = level(0.5, 0.0625);
            let loud = level(0.5, 0.125);
            assert!(quiet > 0. && loud > quiet, "{name}: {quiet} {loud}");
            assert!(level(1., 0.125) > loud);
            assert_eq!(level(0., 0.125), 0.);
        }
    }
}

#[cfg(feature = "plus")]
#[test]
fn recalled_texture_phase_body_boost_tracks_a_low_note() {
    // A 40 Hz tone straddles DC in the 48 kHz analysis window. Recall a
    // Body-only boost and check its level after the detector settles.
    let original = Session::new(find("TexturePhase").unwrap());
    original.set(0, 0.2);
    original.set(1, 1.);
    original.set(2, 0.);
    original.set(3, 0.);
    let recalled = Session::default();
    recalled.restore(&original.state()).unwrap();
    assert_eq!(recalled.entry().metadata.name, "TexturePhase");
    assert_eq!(recalled.activate(48_000., Layout::Stereo), Some(1024));

    let input: Vec<_> = (0..24_000)
        .map(|i| 0.2 * (std::f64::consts::TAU * f64::from(i) / 1200.).sin())
        .collect();
    let mut left = input.clone();
    let mut right = input.clone();
    let mut block = recalled.block().unwrap();
    for (l, r) in left.chunks_mut(127).zip(right.chunks_mut(127)) {
        block.render(Precision::Double, l, r, 0);
    }
    for channel in [left, right] {
        let error = channel[1024..]
            .iter()
            .zip(&input)
            .skip(12_000)
            .map(|(wet, dry)| (wet - 2. * dry).abs())
            .fold(0., f64::max);
        assert!(error < 0.01, "peak error after recall {error}");
    }
}

#[cfg(feature = "plus")]
#[test]
fn texture_controls_process_past_startup_and_reset_without_allocating() {
    for name in ["TexturePhase", "TextureKalman"] {
        let entry = find(name).expect("linked processor");
        let session = Session::new(entry);
        for (rate, delay) in [
            (44_100., 1024),
            (48_000., 1024),
            (96_000., 2048),
            (192_000., 4096),
        ] {
            assert_eq!(session.activate(rate, Layout::Stereo), Some(delay));
            let delay = delay as usize;
            let input: Vec<_> = (0..delay * 4)
                .map(|i| (i as f64 * 0.27).sin() * 0.25)
                .collect();
            for precision in [Precision::Single, Precision::Double] {
                let mut left = input.clone();
                let mut right: Vec<_> = input.iter().map(|x| -x).collect();
                let report = allocation_counter::measure(|| {
                    let mut block = session.block().unwrap();
                    block.reset();
                    block.set(1, 0.125);
                    for (l, r) in left.chunks_mut(127).zip(right.chunks_mut(127)) {
                        block.render(precision, l, r, 0);
                    }
                });
                assert_eq!((report.count_total, report.count_current), (0, 0));
                assert!(left.iter().chain(&right).all(|x| x.is_finite()));
                assert!(left[delay..].iter().any(|x| x.abs() > 0.001));
                assert!(
                    left[delay..]
                        .iter()
                        .zip(&input)
                        .any(|(x, y)| (x - y).abs() > 0.01)
                );
                assert!(left.iter().zip(&right).all(|(l, r)| (l + r).abs() < 1e-6));
            }
        }
    }
}
