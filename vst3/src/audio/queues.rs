//! Map Consolidated's fixed slots onto the suite's VST3 automation tracks.
use crate::component::{from_kernel, to_kernel};
use airwindows_dsp::Metadata;
use airwindows_vst3_core::automation::{Mode, Parameters, Track};
use rs_consolidated::{BYPASS, Block, COUNT, MONO, Session};
use vst3::{
    ComRef,
    Steinberg::Vst::{IParameterChanges, IParameterChangesTrait},
};

struct Source {
    desc: &'static Metadata,
    values: [f64; COUNT],
}

impl Source {
    fn new(desc: &'static Metadata, value: impl Fn(usize) -> f32) -> Self {
        Self {
            desc,
            values: std::array::from_fn(|i| from_kernel(desc, i, f64::from(value(i)))),
        }
    }
}

impl Parameters for Source {
    fn mode(&self, id: u32) -> Option<Mode> {
        let i = id as usize;
        if i >= COUNT {
            None
        } else if self.desc.setup_parameter() == Some(i) {
            // A latency setting applies to the entire callback, even for a menu.
            Some(Mode::Setup)
        } else if matches!(i, BYPASS | MONO) || self.desc.menu_steps(i) != 0 {
            Some(Mode::Discrete)
        } else {
            Some(Mode::Continuous)
        }
    }

    fn normalized(&self, id: u32) -> f64 {
        self.values[id as usize]
    }
}

pub(super) fn flush(session: &Session, changes: Option<ComRef<'_, IParameterChanges>>) {
    let source = Source::new(session.entry().metadata, |i| session.value(i));
    for (_, i, v) in points(source, changes, 0) {
        session.set(i, v);
    }
}

pub(super) fn events<'a>(
    block: &Block<'_>,
    changes: Option<ComRef<'a, IParameterChanges>>,
    frames: usize,
) -> impl Iterator<Item = (usize, usize, f32)> + 'a {
    let source = Source::new(block.entry().metadata, |i| block.value(i));
    points(source, changes, frames)
}

#[expect(
    unsafe_code,
    reason = "inspect borrowed parameter queues for the duration of process"
)]
fn points<'a>(
    source: Source,
    changes: Option<ComRef<'a, IParameterChanges>>,
    frames: usize,
) -> impl Iterator<Item = (usize, usize, f32)> + 'a {
    let count = changes.map_or(0, |p| {
        // SAFETY: A non-null host list remains live for this process call.
        unsafe { p.getParameterCount() }.clamp(0, COUNT as i32) as usize
    });
    let mut tracks = [Track::START; COUNT];
    let mut at = 0;
    let mut index = 0;
    let mut next = frames;
    std::iter::from_fn(move || {
        loop {
            if index >= count {
                if next >= frames {
                    return None;
                }
                at = next;
                next = frames;
                index = 0;
            }
            let i = index;
            index += 1;
            let track = &mut tracks[i];
            track.advance(&source, at, frames, || {
                // SAFETY: i is within the reported queue count. The host
                // keeps the queue alive through this process call.
                unsafe { ComRef::from_raw(changes?.getParameterData(i as i32)) }
            });
            if let Some(boundary) = track.next_boundary(at) {
                next = next.min(boundary);
            }
            if let Some((id, value)) = track.update() {
                let index = id as usize;
                return Some((at, index, to_kernel(source.desc, index, value) as f32));
            }
        }
    })
}

#[test]
fn latency_takes_precedence_over_menu_automation() {
    use airwindows_dsp::{Menu, Parameter};
    const SETUP: Metadata = Metadata::stereo(
        "SetupTest",
        &[
            Parameter::new("Drive", 0.5),
            Parameter::new("Output", 1.),
            Parameter::new("Quality", 2. / 3.).menu(Menu::indexed(&["1×", "2×", "4×", "8×"])),
            Parameter::new("Circuit", 1.).menu(Menu::indexed(&["A", "B"])),
        ],
    )
    .with_setup_latency(2, |quality| (quality * 3.).round() as u32, 2);
    let source = Source::new(&SETUP, |i| SETUP.params.get(i).map_or(0., |p| p.default));
    assert_eq!(source.mode(2), Some(Mode::Setup));
    assert_eq!(source.normalized(2), 2. / 3.);
    assert_eq!(source.mode(3), Some(Mode::Discrete));
    assert_eq!(source.mode(BYPASS as u32), Some(Mode::Discrete));
    assert_eq!(source.mode(MONO as u32), Some(Mode::Discrete));
    assert_eq!(source.mode(0), Some(Mode::Continuous));
    assert_eq!(source.mode(COUNT as u32), None);
    assert_eq!(source.mode(u32::MAX), None);
}
