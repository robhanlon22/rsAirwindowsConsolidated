//! Capture the editor's VST3 automation calls on the host UI thread.
use crate::gesture::{Edits, RAISED, REPLACE};
use airwindows_host_kit::{Vst3Frame, Window};
use airwindows_panel::Edit;
use anyhow::{Context, Result, ensure};
use std::ptr::null_mut;
use vst3::{
    Class, ComPtr, ComWrapper,
    Steinberg::{
        Vst::{IComponentHandler, IComponentHandlerTrait, IEditController, IEditControllerTrait},
        kResultOk, tresult,
    },
};

impl Class for Edits {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for Edits {
    unsafe fn beginEdit(&self, id: u32) -> tresult {
        self.push(Edit::Begin(id as usize));
        kResultOk
    }
    unsafe fn performEdit(&self, id: u32, value: f64) -> tresult {
        self.push(Edit::Set(id as usize, value as f32));
        kResultOk
    }
    unsafe fn endEdit(&self, id: u32) -> tresult {
        self.push(Edit::End(id as usize));
        kResultOk
    }
    unsafe fn restartComponent(&self, _: i32) -> tresult {
        kResultOk
    }
}

pub(super) fn check(
    controller: &ComPtr<IEditController>,
    frame: &Vst3Frame,
    parent: &Window,
    pass: usize,
) -> Result<()> {
    let edits = ComWrapper::new(Edits::default());
    let handler = edits
        .as_com_ref::<IComponentHandler>()
        .context("VST3 handler")?;
    // SAFETY: The initialized controller retains the handler through the drag.
    // All callbacks and the final disconnect happen on this thread.
    unsafe {
        let before = controller.getParamNormalized(0);
        ensure!(controller.setComponentHandler(handler.as_ptr()) == kResultOk);
        let mut timer = Ok(());
        let result = parent.drag(REPLACE, RAISED, pass, || {
            if let Err(err) = frame.check(true) {
                timer = Err(err);
                return (0, true);
            }
            edits.progress()
        });
        ensure!(controller.setComponentHandler(null_mut()) == kResultOk);
        timer?;
        result?;
        let after = controller.getParamNormalized(0);
        ensure!(before != after && edits.finish(0)? == after as f32);
        ensure!(controller.setParamNormalized(0, before) == kResultOk);
    }
    Ok(())
}
