//! Deliver X11 child events on VST3's UI thread.
use rs_consolidated_editor::Editor;
use std::rc::{Rc, Weak};
use vst3::{
    Class, ComPtr, ComWrapper,
    Steinberg::{
        IPlugFrame,
        Linux::{IRunLoop, IRunLoopTrait, ITimerHandler, ITimerHandlerTrait},
        kResultOk,
    },
};

struct Callback(Weak<Editor>);

impl Class for Callback {
    type Interfaces = (ITimerHandler,);
}

#[expect(unsafe_code, reason = "VST3 timer callback ABI")]
impl ITimerHandlerTrait for Callback {
    unsafe fn onTimer(&self) {
        if let Some(child) = self.0.upgrade() {
            child.poll();
        }
    }
}

pub(super) struct Timer {
    run_loop: ComPtr<IRunLoop>,
    handler: ComPtr<ITimerHandler>,
}

#[expect(unsafe_code, reason = "register with the host run loop")]
impl Timer {
    pub(super) fn start(frame: &ComPtr<IPlugFrame>, child: &Rc<Editor>) -> Option<Self> {
        let run_loop = frame.cast::<IRunLoop>()?;
        let handler =
            ComWrapper::new(Callback(Rc::downgrade(child))).to_com_ptr::<ITimerHandler>()?;
        // SAFETY: Timer holds both references until unregistration in Drop.
        if unsafe { run_loop.registerTimer(handler.as_ptr(), 25) } != kResultOk {
            return None;
        }
        Some(Self { run_loop, handler })
    }
}

#[expect(unsafe_code, reason = "release the previous timer registration")]
impl Drop for Timer {
    fn drop(&mut self) {
        // SAFETY: This exact handler is registered on the retained loop.
        unsafe {
            self.run_loop.unregisterTimer(self.handler.as_ptr());
        }
    }
}
