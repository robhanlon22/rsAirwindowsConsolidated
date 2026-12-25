//! The complete ABI is internal to the Rack binary. See bridge.cpp for callers.
use super::{Frame, Module, Routing};
use rs_consolidated::{Parameters, SLOTS};
use rs_consolidated_catalog::{Browser, Collection, GALACTIC, Order, at, entries, find};
use std::{
    ffi::{CStr, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
};

fn checked<T: Default>(call: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_default()
}

#[unsafe(no_mangle)]
extern "C" fn awc_new() -> *mut Module {
    checked(|| Box::into_raw(Box::new(Module::new())))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn awc_free(module: *mut Module) {
    if !module.is_null() {
        // SAFETY: Only Rack's destructor calls this once after the last callback.
        checked(|| drop(unsafe { Box::from_raw(module) }));
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn awc_prepare(
    module: *const Module,
    index: u32,
    mode: u32,
    size: u32,
    rate: f32,
) -> bool {
    checked(|| {
        // SAFETY: Rack owns this allocation from awc_new through awc_free.
        let Some(module) = (unsafe { module.as_ref() }) else {
            return false;
        };
        let (Some(entry), Some(routing)) = (at(index as usize), Routing::from_id(mode)) else {
            return false;
        };
        module.prepare(entry, routing, size as usize, f64::from(rate))
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn awc_process(module: *const Module, frame: *mut Frame) {
    // SAFETY: Rack lends this live module's initialized frame exclusively to this callback.
    let Some(frame) = (unsafe { frame.as_mut() }) else {
        return;
    };
    let ok = checked(|| {
        // SAFETY: The host holds a live module across process().
        let Some(module) = (unsafe { module.as_ref() }) else {
            return false;
        };
        module.process(frame);
        true
    });
    if !ok {
        frame.clear();
    }
}

#[unsafe(no_mangle)]
extern "C" fn awc_count() -> u32 {
    entries().len() as u32
}
#[unsafe(no_mangle)]
unsafe extern "C" fn awc_find(name: *const c_char) -> u32 {
    checked(|| {
        if name.is_null() {
            return GALACTIC.index() as u32;
        }
        // SAFETY: The SDK passes a live NUL-terminated JSON or C++ string.
        let name = unsafe { CStr::from_ptr(name) }.to_str().ok();
        name.and_then(find).unwrap_or(GALACTIC).index() as u32
    })
}
#[unsafe(no_mangle)]
extern "C" fn awc_params(index: u32) -> u32 {
    at(index as usize).map_or(0, |entry| entry.metadata.params.len() as u32)
}

#[unsafe(no_mangle)]
extern "C" fn awc_default(index: u32, param: u32) -> f32 {
    at(index as usize).map_or(0., |entry| entry.default_value(param as usize))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn awc_text(
    index: u32,
    field: u32,
    param: u32,
    value: f32,
    out: *mut u8,
    capacity: usize,
) {
    if out.is_null() || capacity == 0 {
        return;
    }
    // SAFETY: bridge.cpp passes a unique byte array with its size.
    let out = unsafe { std::slice::from_raw_parts_mut(out, capacity) };
    out[0] = 0;
    checked(|| {
        let Some(entry) = at(index as usize) else {
            return;
        };
        let i = param as usize;
        let formatted;
        let text = match field {
            0 => entry.metadata.name,
            1 => entry.category,
            2 => entry.summary,
            3 if i < SLOTS => entry.label(i).unwrap_or("Unused"),
            4 if i < entry.metadata.params.len() => {
                formatted = entry.display(i, value);
                &formatted
            }
            _ => return,
        };
        let len = text.floor_char_boundary(capacity - 1);
        out[..len].copy_from_slice(&text.as_bytes()[..len]);
        out[len] = 0;
    });
}

#[unsafe(no_mangle)]
unsafe extern "C" fn awc_parse(index: u32, param: u32, input: *const c_char) -> f32 {
    checked(|| {
        if input.is_null() {
            return -1.;
        }
        // SAFETY: input is the c_str of the caller's live std::string.
        let text = unsafe { CStr::from_ptr(input) }
            .to_str()
            .unwrap_or_default();
        at(index as usize)
            .filter(|e| (param as usize) < e.metadata.params.len())
            .and_then(|e| e.parse(param as usize, text))
            .unwrap_or(-1.)
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn awc_list(
    collection: u32,
    ranked: bool,
    query: *const c_char,
    ids: *mut u32,
    capacity: usize,
) -> usize {
    checked(|| {
        if query.is_null() || ids.is_null() {
            return 0;
        }
        // SAFETY: query is a live C++ string and ids is a separate, uniquely borrowed array.
        let query = unsafe { CStr::from_ptr(query) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: Caller allocates capacity initialized indices for this list.
        let out = unsafe { std::slice::from_raw_parts_mut(ids, capacity) };
        let browser = Browser {
            query,
            collection: Collection::ALL
                .get(collection as usize)
                .copied()
                .unwrap_or(Collection::All),
            order: if ranked {
                Order::Chris
            } else {
                Order::Alphabetical
            },
            ..Browser::default()
        };
        let results = browser.results();
        for (id, e) in out.iter_mut().zip(&results) {
            *id = e.index() as u32;
        }
        results.len().min(capacity)
    })
}

const _: () = assert!(size_of::<Frame>() == 1148);
