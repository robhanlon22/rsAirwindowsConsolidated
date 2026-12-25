//! Exercise the Linux timer contract without depending on a particular DAW.
use anyhow::{Context, Result, ensure};
use std::cell::RefCell;
use vst3::{
    Class, ComPtr, ComRef, ComWrapper,
    Steinberg::{
        IPlugFrame, IPlugFrameTrait, IPlugView,
        Linux::{
            FileDescriptor, IEventHandler, IRunLoop, IRunLoopTrait, ITimerHandler,
            ITimerHandlerTrait, TimerInterval,
        },
        ViewRect, kNotImplemented, kResultFalse, kResultOk, tresult,
    },
};
pub(super) struct Frame(RefCell<Option<ComPtr<ITimerHandler>>>);
impl Class for Frame {
    type Interfaces = (IPlugFrame, IRunLoop);
}
impl IPlugFrameTrait for Frame {
    unsafe fn resizeView(&self, _: *mut IPlugView, _: *mut ViewRect) -> tresult {
        kNotImplemented
    }
}
impl IRunLoopTrait for Frame {
    unsafe fn registerEventHandler(&self, _: *mut IEventHandler, _: FileDescriptor) -> tresult {
        kNotImplemented
    }
    unsafe fn unregisterEventHandler(&self, _: *mut IEventHandler) -> tresult {
        kNotImplemented
    }
    unsafe fn registerTimer(&self, handler: *mut ITimerHandler, ms: TimerInterval) -> tresult {
        // SAFETY: The plug-in lends a live timer for registration.
        let Some(handler) = (unsafe { ComRef::from_raw(handler) }) else {
            return kResultFalse;
        };
        if self.0.borrow().is_some() || ms == 0 {
            return kResultFalse;
        }
        self.0.replace(Some(handler.to_com_ptr()));
        kResultOk
    }
    unsafe fn unregisterTimer(&self, handler: *mut ITimerHandler) -> tresult {
        if self
            .0
            .borrow()
            .as_ref()
            .is_none_or(|h| h.as_ptr() != handler)
        {
            return kResultFalse;
        }
        drop(self.0.take());
        kResultOk
    }
}
impl Frame {
    pub(super) fn create() -> Result<(ComWrapper<Self>, ComPtr<IPlugFrame>)> {
        let frame = ComWrapper::new(Self(RefCell::default()));
        let ptr = frame.to_com_ptr().context("no IPlugFrame")?;
        Ok((frame, ptr))
    }
    pub(super) fn check(&self, attached: bool) -> Result<()> {
        let timer = self.0.borrow().clone();
        ensure!(
            timer.is_some() == (cfg!(target_os = "linux") && attached),
            "VST3 timer registration"
        );
        if let Some(timer) = timer {
            // SAFETY: Poll only a registered, retained timer on the UI thread.
            unsafe {
                timer.onTimer();
            }
        }
        Ok(())
    }
}
