use super::{Frame, Module, Routing, SLOTS, routing::Port};
use rs_consolidated_catalog::{GALACTIC, find};

fn frame() -> Frame {
    Frame {
        inputs: [Port::default(); 2],
        cv: [Port::default(); 10],
        knobs: [0.5; SLOTS],
        atten: [0.; 10],
        input_gain: 1.,
        output_gain: 1.,
        outputs: [Port::default(); 2],
    }
}
fn cable(n: u32, start: f32) -> Port {
    Port {
        channels: n,
        voltages: std::array::from_fn(|i| start + i as f32 * 0.125),
    }
}
fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 2e-5, "{a} != {b}");
}
fn wire(module: &Module, routing: Routing, size: usize) {
    let entry = find("BitShiftGain").expect("factory wire");
    assert!(module.prepare(entry, routing, size, 48_000.));
}

#[test]
fn delay_gain_and_unconnected_right_input() {
    let m = Module::new();
    for size in [4, 8, 16, 32, 64] {
        wire(&m, Routing::Sum, size);
        let mut f = frame();
        f.output_gain = 0.5;
        f.input_gain = 0.25;
        for t in 0..size * 4 {
            f.inputs[0] = cable(2, t as f32 / 64.);
            m.process(&mut f);
            for output in f.outputs {
                let x = if t + 1 < size {
                    0.
                } else {
                    ((t + 1 - size) as f32 / 32. + 0.125) * 0.125
                };
                close(output.get(0), x);
            }
        }
    }
}
#[test]
fn mixmaster_pairs_round_trip_on_both_cables() {
    let pack = Module::new();
    let unpack = Module::new();
    let through = Module::new();
    for n in 1..=16 {
        wire(&pack, Routing::Pack, 4);
        wire(&unpack, Routing::Unpack, 4);
        wire(&through, Routing::Interleaved, 4);
        let mut a = frame();
        let mut b = frame();
        let mut c = frame();
        a.inputs = [cable(n, 0.25), cable(n, -4.)];
        for _ in 0..10 {
            pack.process(&mut a);
            b.inputs = a.outputs;
            through.process(&mut b);
            c.inputs = b.outputs;
            unpack.process(&mut c);
        }
        for (input, output) in a.inputs.into_iter().zip(c.outputs) {
            assert_eq!(output.channels, n);
            for i in 0..n as usize {
                close(input.get(i), output.get(i));
            }
        }
    }
}
#[test]
fn sum_interleaved_odd_lengths_without_using_stale_channels() {
    let m = Module::new();
    wire(&m, Routing::InterleavedSum, 4);
    let mut f = frame();
    f.inputs = [cable(3, 0.25), cable(2, 0.125)];
    for _ in 0..4 {
        m.process(&mut f)
    }
    close(f.outputs[0].get(0), 0.875);
    close(f.outputs[1].get(0), 0.625);
}
#[test]
fn poly_cv_is_per_voice_and_mono_cv_broadcasts() {
    let m = Module::new();
    let entry = find("DCVoltage").expect("offset");
    for count in [1, 3] {
        assert!(m.prepare(entry, Routing::Poly, 4, 44_100.));
        let mut f = frame();
        f.inputs[0] = cable(3, 0.25);
        f.cv[0] = cable(count, 0.5);
        f.atten[0] = -0.5;
        for _ in 0..16 {
            m.process(&mut f)
        }
        for i in 0..3 {
            let offset = f.cv[0].get(if count == 1 { 0 } else { i });
            for output in f.outputs {
                close(output.get(i), f.inputs[0].get(i) - offset);
            }
        }
    }
}
#[test]
fn changing_cv_drives_the_same_ramps_as_the_standalone_processor() {
    let entry = find("DCVoltage").expect("offset");
    let descriptor = airwindows_processors::entries()
        .nth(entry.index())
        .expect("processor")
        .descriptor();
    let m = Module::new();
    let mut f = frame();
    f.inputs[0] = cable(1, 0.);
    f.atten[0] = 1.;
    for rate in [44_100., 48_000., 96_000., 192_000.] {
        for size in [4, 8, 16, 32, 64] {
            let mut direct = (descriptor.activate)(rate);
            assert!(m.prepare(entry, Routing::Sum, size, rate));
            let mut expected = std::collections::VecDeque::from(vec![0.; size - 1]);
            for (volts, target) in [(0., 0.5), (2.5, 1.), (-4., 0.), (1.25, 0.75), (0., 0.5)] {
                let mut left = vec![0.; size];
                let mut right = vec![0.; size];
                direct.process_f32(rate, &[target], &mut left, &mut right);
                expected.extend(left.iter().map(|x| *x as f32 * 5.));
                for i in 0..size {
                    f.cv[0] = cable(1, if i == size - 1 { volts } else { -2.5 });
                    m.process(&mut f);
                    let sample = expected.pop_front().expect("queued sample");
                    for output in f.outputs {
                        assert_eq!(output.get(0), sample);
                    }
                }
            }
        }
    }
}

#[test]
fn replacing_voices_and_switching_clocks_never_allocates_in_process() {
    let m = Module::new();
    let mut f = frame();
    for rate in [44_100., 48_000., 96_000., 192_000.] {
        assert!(m.prepare(GALACTIC, Routing::Sum, 4, rate));
        for mode in 0..6 {
            wire(&m, Routing::from_id(mode).expect("mode"), 4);
            let alloc = allocation_counter::measure(|| {
                for count in [1, 16, 2, 11, 12, 3, 16, 16] {
                    f.inputs[0] = cable(count, 1.);
                    m.process(&mut f);
                }
            });
            assert_eq!(alloc.count_total, 0);
            assert_eq!(alloc.count_current, 0);
        }
    }
    assert!(!m.prepare(GALACTIC, Routing::Sum, 0, 48_000.));
    m.process(&mut f);
    assert_eq!(f.outputs[0].get(0), 0.);
    assert!(!m.prepare(GALACTIC, Routing::Sum, 4, 0.));
}
