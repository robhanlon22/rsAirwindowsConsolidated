//! Converted CLAP clocks. Exercise both processor precisions independently
//! of the CLAP test host and its view of delay compensation.
use airwindows_dsp::Precision;
use rs_consolidated::catalog::find;
use rs_consolidated::{BYPASS, Layout, OUTPUT, Session, UNITY};
use std::f64::consts::TAU;

const PRECISIONS: [Precision; 2] = [Precision::Single, Precision::Double];

fn activate(name: &str, rate: f64, layout: Layout) -> Session {
    let session = Session::new(find(name).expect("test effect"));
    let latency = session.activate_with_conversion(rate, layout);
    assert_eq!(latency, Some(session.latency()), "{name} at {rate}");
    assert_eq!(session.rate(), rate);
    assert!(!session.latency_changed());
    session
}

fn peak(plane: &[f64]) -> usize {
    plane
        .iter()
        .enumerate()
        .max_by(|(_, x), (_, y)| x.abs().total_cmp(&y.abs()))
        .expect("test signal")
        .0
}

#[test]
fn converted_impulses_and_exact_dry_path_share_the_reported_delay() {
    // ClipOnly always delays by one processor sample. At 8 kHz that is
    // one sixth of a host frame, rounded up for compensation. Conversion
    // adds two 64-frame filters at the slower of the two rates.
    for (rate, expected) in [
        (1_234.567_8, 129),
        (8_000., 129),
        (22_050., 129),
        (32_000., 129),
        (44_100., 1),
        (48_000., 1),
        (192_000., 1),
        (384_000., 258),
        (768_000., 516),
    ] {
        for precision in PRECISIONS {
            let session = activate("ClipOnly", rate, Layout::MonoToStereo);
            let delay = session.latency() as usize;
            assert_eq!(delay, expected, "{rate} Hz");
            let mut l = vec![0.; 2 * delay + 33];
            l[12] = 0.25;
            let mut r = vec![f64::NAN; l.len()];
            let mut block = session.block().expect("active");
            block.render(precision, &mut l, &mut r, 0);
            assert_eq!(peak(&l), 12 + delay, "{rate} Hz {precision:?}");
            assert!((l.iter().sum::<f64>() - 0.25).abs() < 0.00001);
            assert_eq!(l, r);

            block.reset();
            block.set(BYPASS, 1.);
            l.fill(0.);
            l[12] = 0.25;
            block.render(precision, &mut l, &mut r, 0);
            assert_eq!(l[12 + delay], 0.25);
            assert_eq!(l.iter().filter(|&&x| x != 0.).count(), 1);
            assert_eq!(l, r);
        }
    }
}

#[test]
fn changes_follow_the_input_filter_and_survive_tiny_callbacks() {
    // An output trim pulse on DC gives one active slow-clock sample. The
    // upsampling direction emits a group, the other takes the next tick.
    for (rate, stride) in [
        (8_000., 1usize),
        (12_345.678, 1),
        (384_000., 2),
        (768_000., 4),
    ] {
        for precision in PRECISIONS {
            let session = activate("BitShiftGain", rate, Layout::Stereo);
            let at = 513usize;
            let expected = at.next_multiple_of(stride) + session.latency() as usize;
            let n = expected + 300;
            let changes = [
                (at, OUTPUT, 0.1),
                (at, OUTPUT, UNITY),
                (at + stride, OUTPUT, 0.),
            ];
            let render = |size| {
                session.set(OUTPUT, 0.);
                let mut left = vec![0.25; n];
                let mut right = vec![-0.125; n];
                let measured = allocation_counter::measure(|| {
                    session.block().expect("active").reset();
                    for (index, (l, r)) in left
                        .chunks_mut(size)
                        .zip(right.chunks_mut(size))
                        .enumerate()
                    {
                        let start = index * size;
                        let end = start + l.len();
                        let events = changes
                            .iter()
                            .copied()
                            .filter(|(t, _, _)| (start..end).contains(t))
                            .map(|(t, i, v)| (t - start, i, v));
                        session
                            .block()
                            .expect("active")
                            .automate(precision, l, r, events);
                        if end == at + 1 {
                            assert_eq!(session.value(OUTPUT), UNITY);
                        }
                    }
                });
                assert_eq!((measured.count_total, measured.count_current), (0, 0));
                assert_eq!(session.value(OUTPUT), 0.);
                assert_eq!(
                    peak(&left),
                    expected,
                    "{rate} Hz {precision:?} block {size}"
                );
                assert!(left[expected] > 0.1);
                assert!(
                    left.iter()
                        .zip(right)
                        .all(|(x, y)| (0.5 * x + y).abs() < 1e-7)
                );
                left
            };
            let whole = render(n);
            assert_eq!(whole, render(17));
            assert_eq!(whole, render(1));
        }
    }
}

#[test]
fn fast_hosts_reject_folding_and_keep_the_passband_in_phase() {
    for precision in PRECISIONS {
        let rate = 768_000.;
        let session = activate("BitShiftGain", rate, Layout::Stereo);
        let sine = |hz: f64| {
            (0..5007)
                .map(|i| 0.5 * (TAU * hz * i as f64 / rate).sin())
                .collect::<Vec<_>>()
        };
        let mut left = sine(81_000.);
        let original = left.clone();
        // Would alias to 42 kHz in the 192 kHz processor.
        let mut right = sine(150_000.);
        session
            .block()
            .expect("active")
            .render(precision, &mut left, &mut right, 0);
        let delay = session.latency() as usize;
        for i in 2 * delay..left.len() {
            assert!(
                (left[i] - original[i - delay]).abs() < 1e-5,
                "passband at {i}"
            );
            assert!(right[i].abs() < 1e-5, "alias at {i}");
        }
    }
}

#[test]
fn dense_edits_reset_and_bypass_need_no_heap_or_stale_audio() {
    for rate in [1_000., 8_000., 768_000., 1_000_000.] {
        let session = activate("BitShiftGain", rate, Layout::Mono);
        let n = session.latency() as usize + 377;
        let mut left = vec![0.5; n];
        let mut right = vec![0.; n];
        for precision in PRECISIONS {
            let report = allocation_counter::measure(|| {
                let mut block = session.block().expect("active");
                block.automate(
                    precision,
                    &mut left,
                    &mut right,
                    (0..n).map(|i| (i, OUTPUT, i as f32 / n as f32)),
                );
                block.reset();
                block.set(OUTPUT, 0.);
                left.fill(0.5);
                let start = n - 330;
                let end = start + 37;
                block.automate(
                    precision,
                    &mut left,
                    &mut right,
                    [(start, BYPASS, 1.), (end, BYPASS, 0.)],
                );
                for (i, &x) in left.iter().enumerate() {
                    assert_eq!(
                        x,
                        if (start..end).contains(&i) { 0.5 } else { 0. },
                        "{rate} Hz at {i}"
                    );
                }
            });
            assert_eq!((report.count_total, report.count_current), (0, 0));
        }
    }
}

#[cfg(feature = "plus")]
#[test]
fn reactivation_checks_internal_latency_even_if_host_frames_round_the_same() {
    let session = activate("Madoggy", 1_000., Layout::Stereo);
    let latency = session.latency();
    session.set(2, 1.);
    assert_eq!(latency, session.latency());
    assert!(session.latency_changed());
    let mut input = vec![0.25; latency as usize + 1];
    let mut right = input.clone();
    session
        .block()
        .expect("active")
        .render(Precision::Double, &mut input, &mut right, 0);
    assert!(input[..latency as usize].iter().all(|&x| x == 0.));
    assert_eq!(input[latency as usize], 0.25);
    assert_eq!(
        session.activate_with_conversion(1_000., Layout::Stereo),
        Some(latency)
    );
    assert!(!session.latency_changed());
}

#[test]
fn unsupported_clocks_do_not_replace_the_session() {
    let session = activate("Galactic", 1_000., Layout::Stereo);
    let generation = session.generation();
    for invalid in [f64::NAN, f64::INFINITY, -1., 0., 999.9, 1_000_001.] {
        assert_eq!(
            session.activate_with_conversion(invalid, Layout::Mono),
            None
        );
        assert_eq!(session.generation(), generation);
    }
}

#[test]
fn a_two_millisecond_control_ramp_keeps_its_duration_and_freezes_on_bypass() {
    for rate in [8_000., 32_000., 384_000., 768_000.] {
        for precision in PRECISIONS {
            let session = activate("DCVoltage", rate, Layout::Stereo);
            let delay = session.latency() as usize;
            let at = 128;
            let ms = (rate / 1000.) as usize;
            let pause = at + delay + ms;
            let render = |gap| {
                session.set(0, 0.5);
                let mut block = session.block().expect("active");
                block.reset();
                let mut l = vec![0.; at + delay * 2 + ms * 4 + gap];
                let mut r = l.clone();
                block.automate(
                    precision,
                    &mut l,
                    &mut r,
                    [
                        (at, 0, 0.75),
                        (pause, BYPASS, 1.),
                        (pause + gap, BYPASS, 0.),
                    ],
                );
                assert!(l[pause..pause + gap].iter().all(|&x| x == 0.));
                l.drain(pause..pause + gap);
                l
            };
            let wet = render(0);
            assert!(
                (0.12..0.28).contains(&wet[pause]),
                "{rate} Hz midpoint {}",
                wet[pause]
            );
            assert!(
                (wet[pause + ms] - 0.5).abs() < 0.01,
                "{rate} Hz settling {}",
                wet[pause + ms]
            );
            let resumed = render(37);
            assert!(
                wet.iter().zip(resumed).all(|(a, b)| (a - b).abs() < 1e-7),
                "frozen ramp at {rate}"
            );
        }
    }
}
