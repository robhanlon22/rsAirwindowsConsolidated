//! Compare host-precision output with the original C++ callback. See validation/original.py.
#![forbid(unsafe_code)]
use airwindows_dsp::Precision;
use rs_consolidated::{BYPASS, INPUT, Layout, MONO, OUTPUT, Session};
use rs_consolidated_catalog::find;

const FRAMES: usize = 23;

fn main() {
    let path = std::env::args_os().nth(1).expect("upstream renders");
    let text = std::fs::read_to_string(path).expect("read upstream renders");
    let mut different = std::collections::BTreeMap::<_, (usize, f64)>::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let name = words.next().expect("effect");
        let entry = find(name).expect("pinned processor");
        let session = Session::new(entry);
        let rate = words.next().expect("rate").parse().expect("Hz");
        let precision = match words.next() {
            Some("4") => Precision::Single,
            Some("8") => Precision::Double,
            _ => panic!("unknown precision"),
        };
        let mode = words.next().expect("channel mode");
        let layout = match mode {
            "0" => Layout::Stereo,
            "1" => Layout::MonoToStereo,
            "2" | "3" => Layout::Mono,
            _ => panic!("unknown layout"),
        };
        session.set(MONO, f32::from(mode == "3"));
        for i in [BYPASS, INPUT, OUTPUT]
            .into_iter()
            .chain(0..entry.metadata.params.len())
        {
            let setting = words.next().expect("control").parse().expect("float");
            assert!(session.set(i, setting));
        }
        assert_eq!(session.activate(rate, layout), Some(0), "{name}");
        let mut l: [f64; FRAMES] = std::array::from_fn(|i| ((i * 7 % 31) as f64 - 15.25) / 64.);
        let mut r: [f64; FRAMES] = std::array::from_fn(|i| ((i * 5 % 23) as f64 - 10.75) / 32.);
        session
            .block()
            .expect("active")
            .render(precision, &mut l, &mut r, 0);
        for x in l.into_iter().chain(r).take(layout.outputs() * FRAMES) {
            let expected: f64 = words.next().expect("output").parse().expect("float");
            let output = if precision.is_single() {
                f64::from(x as f32)
            } else {
                x
            };
            if output != expected {
                let summary = different.entry((name, precision.is_single())).or_default();
                summary.0 += 1;
                summary.1 = summary.1.max((output - expected).abs());
            }
        }
        assert!(words.next().is_none(), "{name} trailing samples");
    }
    assert_eq!(text.lines().count(), 960);
    assert!(
        different.is_empty(),
        "Host sample mismatches (name, single): {different:?}"
    );
    println!("All 960 airwin2rack callback renders matched at host precision.");
}
