//! The LV2 host owns the port buffers. The instance owns its scratch planes.
use super::{FIRST, LATENCY, PORTS, URI, state};
use airwindows_dsp::Precision;
use atomic_refcell::AtomicRefCell;
use lv2_sys::{LV2_Descriptor, LV2_Feature, LV2_Handle};
use rs_consolidated::{COUNT, Layout, Parameters, Sample, Session};
use rs_consolidated_catalog::GALACTIC;
use std::{
    ffi::{CStr, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::{null, null_mut},
};

const CHUNK: usize = 8192;

struct Buffers {
    ports: [*mut f32; PORTS],
    previous: [f32; COUNT],
    left: Vec<f64>,
    right: Vec<f64>,
}

pub(super) struct Plugin {
    pub(super) session: Session,
    pub(super) ids: state::Ids,
    buffers: AtomicRefCell<Buffers>,
}

impl Plugin {
    // The host initializes control buffers from the Turtle defaults. A
    // stored startup choice or a state restore takes precedence until a port
    // actually changes. A GUI edit already lives in the same Session.
    fn new(rate: f64, ids: state::Ids) -> Option<Self> {
        let session = rs_consolidated_editor::session();
        session.activate(rate, Layout::Stereo)?;
        Some(Self {
            session,
            ids,
            buffers: AtomicRefCell::new(Buffers {
                ports: [null_mut(); PORTS],
                previous: std::array::from_fn(|i| GALACTIC.default_value(i)),
                left: vec![0.; CHUNK],
                right: vec![0.; CHUNK],
            }),
        })
    }

    unsafe fn process(&self, n: usize) {
        let Ok(mut b) = self.buffers.try_borrow_mut() else {
            return;
        };
        let Buffers {
            ports,
            previous,
            left,
            right,
        } = &mut *b;
        let Some(mut block) = self.session.block() else {
            return;
        };
        for (i, old) in previous.iter_mut().enumerate() {
            let port = ports[FIRST + i];
            if !port.is_null() {
                // SAFETY: A connected LV2 control port points at one host float.
                let value = unsafe { port.read() };
                if value.is_finite() && *old != value {
                    *old = value;
                    block.set(i, value);
                }
            }
        }
        if !ports[LATENCY].is_null() {
            // SAFETY: The host provides writable storage for the latency output.
            unsafe { ports[LATENCY].write(self.session.latency() as f32) };
        }
        if ports[..FIRST].iter().any(|p| p.is_null()) {
            return;
        }
        for start in (0..n).step_by(CHUNK) {
            let count = CHUNK.min(n - start);
            let l = &mut left[..count];
            let r = &mut right[..count];
            for (frame, (a, b)) in l.iter_mut().zip(&mut *r).enumerate() {
                // SAFETY: The two input ports contain n samples. Stage both
                // channels before writing either, including crossed in-place pairs.
                unsafe {
                    *a = ports[0].add(start + frame).read().input();
                    *b = ports[1].add(start + frame).read().input();
                }
            }
            block.render(Precision::Single, l, r, n - start - count);
            for (frame, (&a, &b)) in l.iter().zip(r.iter()).enumerate() {
                // SAFETY: Both connected output planes hold n samples.
                unsafe {
                    ports[2].add(start + frame).write(f32::output(a));
                    ports[3].add(start + frame).write(f32::output(b));
                }
            }
        }
    }
}

pub(super) unsafe fn feature(
    features: *const *const LV2_Feature,
    key: &[u8],
) -> Option<*mut c_void> {
    if features.is_null() {
        return None;
    }
    let mut cursor = features;
    // SAFETY: LV2 specifies a null-terminated array of feature pointers.
    while let Some(f) = unsafe { (*cursor).as_ref() } {
        // SAFETY: A feature carries a live, NUL-terminated URI.
        if !f.URI.is_null() && unsafe { CStr::from_ptr(f.URI) }.to_bytes_with_nul() == key {
            return (!f.data.is_null()).then_some(f.data);
        }
        // SAFETY: The current feature is not the list terminator.
        cursor = unsafe { cursor.add(1) };
    }
    None
}

unsafe extern "C" fn instantiate(
    _: *const LV2_Descriptor,
    rate: f64,
    _: *const c_char,
    features: *const *const LV2_Feature,
) -> LV2_Handle {
    catch_unwind(|| {
        // SAFETY: The host lends these features for the instantiation call.
        let ids = unsafe { state::Ids::map(features) }?;
        Some(Box::into_raw(Box::new(Plugin::new(rate, ids)?)).cast())
    })
    .ok()
    .flatten()
    .unwrap_or(null_mut())
}

unsafe extern "C" fn connect(handle: LV2_Handle, index: u32, port: *mut c_void) {
    // SAFETY: The host keeps an instantiated plug-in alive until cleanup.
    if let Some(p) = unsafe { handle.cast::<Plugin>().as_ref() }
        && let Ok(mut b) = p.buffers.try_borrow_mut()
        && let Some(slot) = b.ports.get_mut(index as usize)
    {
        *slot = port.cast();
    }
}

unsafe extern "C" fn activate(handle: LV2_Handle) {
    // SAFETY: The host keeps an instantiated plug-in alive until cleanup.
    if let Some(p) = unsafe { handle.cast::<Plugin>().as_ref() } {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if let Some(mut b) = p.session.block() {
                b.reset();
            }
        }));
    }
}

unsafe extern "C" fn run(handle: LV2_Handle, n: u32) {
    // SAFETY: The host owns a live instance with connected ports for n samples.
    if let Some(p) = unsafe { handle.cast::<Plugin>().as_ref() } {
        // SAFETY: Port buffers are leased exclusively for this run.
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe { p.process(n as usize) }));
    }
}

unsafe extern "C" fn cleanup(handle: LV2_Handle) {
    if !handle.is_null() {
        // SAFETY: One matching cleanup takes back the original allocation.
        unsafe { drop(Box::from_raw(handle.cast::<Plugin>())) };
    }
}

struct Descriptor(LV2_Descriptor);
// SAFETY: The pointers refer only to static strings and immutable functions.
unsafe impl Sync for Descriptor {}
static DESCRIPTOR: Descriptor = Descriptor(LV2_Descriptor {
    URI: URI.as_ptr(),
    instantiate: Some(instantiate),
    connect_port: Some(connect),
    activate: Some(activate),
    run: Some(run),
    deactivate: None,
    cleanup: Some(cleanup),
    extension_data: Some(state::extension),
});

#[unsafe(no_mangle)]
extern "C" fn lv2_descriptor(index: u32) -> *const LV2_Descriptor {
    if index == 0 { &DESCRIPTOR.0 } else { null() }
}
