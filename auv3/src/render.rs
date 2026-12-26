//! The render block owns the session and its preallocated working storage.
//! Neither object depends on the lifetime of the unit or editor.
#![forbid(unsafe_code)]

use crate::parameters::{self, Controls};
use airwindows_auv3_core::{Automation, Buffers, Internal, RenderBlock, Request};
use airwindows_dsp::Precision;
use atomic_refcell::AtomicRefCell;
use block2::DynBlock;
use objc2_audio_toolbox as au;
use rs_consolidated::{BYPASS, COUNT, Layout, MAX_FRAMES, Sample, Session};
use std::sync::Arc;

struct Storage {
    buffers: Buffers,
    audio: [Vec<f64>; 2],
    automation: Automation<COUNT>,
}
impl Storage {
    fn run(&mut self, request: Request<'_>, controls: &Controls) -> Result<(), i32> {
        let Self {
            buffers,
            audio,
            automation,
        } = self;
        request.process(buffers, |planes, events| {
            let mut block = controls
                .session
                .block()
                .ok_or(au::kAudioUnitErr_CannotDoInCurrentContext)?;
            let entry = block.entry();
            automation.load(events, block.generation(), |i, value| {
                parameters::event(entry, i, value)
            })?;
            let values = std::array::from_fn(|i| block.value(i));
            let n = planes[0].len();
            for (dst, src) in audio.iter_mut().zip(&planes) {
                for (out, &x) in dst.iter_mut().zip(src.iter()) {
                    *out = x.input();
                }
            }
            let [left, right] = audio;
            block.automate(
                Precision::Single,
                &mut left[..n],
                &mut right[..n],
                automation.changes(values, n),
            );
            controls.publish(&block, automation.ramp_targets());
            for (dst, src) in planes.into_iter().zip(audio) {
                for (out, &x) in dst.iter_mut().zip(src.iter()) {
                    *out = f32::output(x);
                }
            }
            Ok(())
        })
    }
}

pub(super) struct Render {
    pub(super) controls: Arc<Controls>,
    storage: Arc<AtomicRefCell<Option<Storage>>>,
    block: RenderBlock,
}

impl Render {
    pub(super) fn new(session: Session) -> Self {
        let controls = Arc::new(Controls::new(session));
        let storage = Arc::new(AtomicRefCell::new(None::<Storage>));
        let params = Arc::clone(&controls);
        let state = Arc::clone(&storage);
        let block = RenderBlock::new(move |request| {
            let mut slot = state
                .try_borrow_mut()
                .map_err(|_| au::kAudioUnitErr_CannotDoInCurrentContext)?;
            let storage = slot.as_mut().ok_or(au::kAudioUnitErr_Uninitialized)?;
            storage.run(request, &params)
        });
        Self {
            controls,
            storage,
            block,
        }
    }
    pub(super) fn block(&self) -> *mut DynBlock<Internal> {
        self.block.as_ptr()
    }
    pub(super) fn bypass(&self) -> bool {
        self.controls.session.value(BYPASS) != 0.
    }
    pub(super) fn set_bypass(&self, value: bool) {
        self.controls.session.set(BYPASS, f32::from(value));
    }
    pub(super) fn prepare(&self, rate: f64, layout: Layout, max: u32) -> bool {
        let Ok(mut slot) = self.storage.try_borrow_mut() else {
            return false;
        };
        let n = max as usize;
        if !(1..=MAX_FRAMES).contains(&n) || self.controls.session.activate(rate, layout).is_none()
        {
            return false;
        }
        let Some(buffers) = Buffers::new(max, layout.inputs(), layout.outputs()) else {
            return false;
        };
        *slot = Some(Storage {
            buffers,
            audio: std::array::from_fn(|_| vec![0.; n]),
            automation: Automation::new(),
        });
        true
    }
    pub(super) fn reset(&self) {
        if let Ok(mut slot) = self.storage.try_borrow_mut()
            && let Some(storage) = slot.as_mut()
            && let Some(mut block) = self.controls.session.block()
        {
            storage.automation.reset();
            self.controls.finish();
            block.reset();
        }
    }
    pub(super) fn release(&self) {
        if let Ok(mut slot) = self.storage.try_borrow_mut() {
            self.controls.finish();
            *slot = None;
        }
    }
}
