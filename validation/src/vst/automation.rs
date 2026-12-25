//! Read-only host queues. The processor borrows the COM objects for one process call.
use rs_consolidated::{BYPASS, OUTPUT, UNITY};
use std::ptr::null_mut;
use vst3::{
    Class, ComPtr, ComWrapper,
    Steinberg::{
        Vst::{IParamValueQueue, IParamValueQueueTrait, IParameterChanges, IParameterChangesTrait},
        kInvalidArgument, kNotImplemented, kResultOk, tresult,
    },
};

struct Queue {
    id: u32,
    points: Vec<(usize, f64)>,
}

impl Class for Queue {
    type Interfaces = (IParamValueQueue,);
}
impl IParamValueQueueTrait for Queue {
    unsafe fn getParameterId(&self) -> u32 {
        self.id
    }
    unsafe fn getPointCount(&self) -> i32 {
        self.points.len() as i32
    }
    unsafe fn getPoint(&self, i: i32, offset: *mut i32, value: *mut f64) -> tresult {
        if offset.is_null() || value.is_null() {
            return kInvalidArgument;
        }
        let Some((at, v)) = self.points.get(i as usize) else {
            return kInvalidArgument;
        };
        // SAFETY: The processor supplies writable offset and value slots.
        unsafe {
            offset.write(*at as i32);
            value.write(*v);
        }
        kResultOk
    }
    unsafe fn addPoint(&self, _: i32, _: f64, _: *mut i32) -> tresult {
        kNotImplemented
    }
}

struct Automation(Vec<ComPtr<IParamValueQueue>>);
impl Class for Automation {
    type Interfaces = (IParameterChanges,);
}
impl IParameterChangesTrait for Automation {
    unsafe fn getParameterCount(&self) -> i32 {
        self.0.len() as i32
    }
    unsafe fn getParameterData(&self, i: i32) -> *mut IParamValueQueue {
        self.0.get(i as usize).map_or(null_mut(), ComPtr::as_ptr)
    }
    unsafe fn addParameterData(&self, _: *const u32, _: *mut i32) -> *mut IParamValueQueue {
        null_mut()
    }
}

pub(super) fn queues() -> ComPtr<IParameterChanges> {
    let track = |id, points| {
        ComWrapper::new(Queue { id, points })
            .to_com_ptr()
            .expect("queue")
    };
    // A host can send a stale parameter ID alongside valid queues. Repeated
    // endpoints must resolve before the ramp, even after the first segment.
    let unknown = track(u32::MAX, vec![(0, 0.)]);
    let trim = track(
        OUTPUT as u32,
        vec![
            (7, 0.8),
            (7, 0.25),
            (12, f64::NAN),
            (23, 0.1),
            (23, 0.75),
            (39, f64::from(UNITY)),
            (crate::N, 0.),
        ],
    );
    let bypass = track(BYPASS as u32, vec![(149, 1.), (511, 0.)]);
    ComWrapper::new(Automation(vec![unknown, trim, bypass]))
        .to_com_ptr()
        .expect("automation")
}

// An implicit point before sample zero and linear ramps between endpoints.
// Use the last value at a repeated time. Switches hold until their timestamp.
pub(super) fn timeline() -> Vec<(usize, usize, f32)> {
    let mut points = Vec::new();
    for (first, len, a, b) in [
        (0, 8, UNITY, 0.25),
        (8, 16, 0.25, 0.75),
        (24, 16, 0.75, UNITY),
    ] {
        for i in 1..=len {
            let value = (f64::from(a) * (len - i) as f64 + f64::from(b) * i as f64) / len as f64;
            points.push((first + i - 1, OUTPUT, value as f32));
        }
    }
    points.extend([(149, BYPASS, 1.), (511, BYPASS, 0.)]);
    points
}
