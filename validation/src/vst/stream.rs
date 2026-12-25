//! Deliberately fragment successful reads and writes to test IBStream transfer.
use anyhow::{Context, Result, ensure};
use std::{
    cell::RefCell,
    ffi::c_void,
    io::{Cursor, Read, Write},
};
use vst3::{
    Class, ComPtr, ComWrapper,
    Steinberg::{
        IBStream, IBStreamTrait,
        Vst::{IComponent, IComponentTrait},
        kInvalidArgument, kNotImplemented, kResultOk, tresult,
    },
};

struct Memory(RefCell<Cursor<Vec<u8>>>);
impl Class for Memory {
    type Interfaces = (IBStream,);
}
impl IBStreamTrait for Memory {
    unsafe fn read(&self, p: *mut c_void, n: i32, actual: *mut i32) -> tresult {
        if p.is_null() || n <= 0 || actual.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: The caller provides n writable bytes. Return at most 13.
        let data = unsafe { std::slice::from_raw_parts_mut(p.cast::<u8>(), n.min(13) as usize) };
        let Ok(count) = self.0.borrow_mut().read(data) else {
            return kInvalidArgument;
        };
        // SAFETY: The caller owns a live count slot.
        unsafe {
            actual.write(count as i32);
        }
        kResultOk
    }
    unsafe fn write(&self, p: *mut c_void, n: i32, actual: *mut i32) -> tresult {
        if p.is_null() || n <= 0 || actual.is_null() {
            return kInvalidArgument;
        }
        // SAFETY: The caller supplies n initialized bytes. Consume at most 17.
        let data = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), n.min(17) as usize) };
        if self.0.borrow_mut().write_all(data).is_err() {
            return kInvalidArgument;
        }
        // SAFETY: The caller owns a live count slot.
        unsafe {
            actual.write(data.len() as i32);
        }
        kResultOk
    }
    unsafe fn seek(&self, _: i64, _: i32, _: *mut i64) -> tresult {
        kNotImplemented
    }
    unsafe fn tell(&self, _: *mut i64) -> tresult {
        kNotImplemented
    }
}

pub(super) fn round_trip(component: &ComPtr<IComponent>, bytes: &[u8]) -> Result<()> {
    let input = ComWrapper::new(Memory(RefCell::new(Cursor::new(bytes.to_vec()))));
    let output = ComWrapper::new(Memory(RefCell::new(Cursor::new(Vec::new()))));
    let read = input.to_com_ptr::<IBStream>().context("read stream")?;
    let write = output.to_com_ptr::<IBStream>().context("write stream")?;
    // SAFETY: Both streams and the component remain live across the calls.
    unsafe {
        ensure!(component.setState(read.as_ptr()) == kResultOk);
        ensure!(
            component.setState(read.as_ptr()) != kResultOk,
            "empty state accepted"
        );
        ensure!(component.getState(write.as_ptr()) == kResultOk);
    }
    ensure!(
        output.0.borrow().get_ref() == bytes,
        "VST3 state changed on round trip"
    );
    Ok(())
}
