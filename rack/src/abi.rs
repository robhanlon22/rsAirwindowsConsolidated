//! The complete ABI is internal to the Rack binary. See bridge.cpp for callers.
use super::prepare;
use airwindows_manual::{Browser, Collection, Order};
use airwindows_rack_core::{Engine, Frame, Routing};
use rs_consolidated::catalog::{GALACTIC, at, entries, find};
use rs_consolidated::{Parameters, SLOTS};
use std::{
    ffi::{CStr, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
};

fn checked<T: Default>(call: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(call)).unwrap_or_default()
}

#[unsafe(no_mangle)]
extern "C" fn awc_new() -> *mut Engine {
    checked(|| Box::into_raw(Box::<Engine>::default()))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn awc_free(module: *mut Engine) {
    if !module.is_null() {
        // SAFETY: Only Rack's destructor calls this once after the last callback.
        checked(|| drop(unsafe { Box::from_raw(module) }));
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn awc_prepare(
    module: *const Engine,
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
            // A patch made with additional processors must never keep playing
            // the previously selected effect under the missing name.
            module.set(None);
            return false;
        };
        prepare(module, entry, routing, size as usize, f64::from(rate))
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn awc_process(module: *const Engine, frame: *mut Frame) {
    // SAFETY: Rack lends this live module's initialized frame exclusively to this callback.
    let Some(frame) = (unsafe { frame.as_mut() }) else {
        return;
    };
    let ok = checked(|| {
        // SAFETY: The host holds a live module across process().
        let Some(module) = (unsafe { module.as_ref() }) else {
            return false;
        };
        module.step(frame);
        true
    });
    if !ok {
        frame.clear();
    }
}

#[unsafe(no_mangle)]
extern "C" fn awc_count() -> u32 {
    entries().count() as u32
}
#[unsafe(no_mangle)]
unsafe extern "C" fn awc_find(name: *const c_char) -> u32 {
    checked(|| {
        if name.is_null() {
            return GALACTIC.index() as u32;
        }
        // SAFETY: The SDK passes a live NUL-terminated JSON or C++ string.
        let name = unsafe { CStr::from_ptr(name) }.to_str().ok();
        name.and_then(find).map_or(u32::MAX, |e| e.index() as u32)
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
) -> usize {
    if out.is_null() || capacity == 0 {
        return 0;
    }
    // SAFETY: bridge.cpp passes a unique byte array with its size.
    let out = unsafe { std::slice::from_raw_parts_mut(out, capacity) };
    out[0] = 0;
    checked(|| {
        let Some(entry) = at(index as usize) else {
            return 0;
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
            5 => entry.guide,
            6 => entry.signal_path,
            7 => entry.article,
            _ => return 0,
        };
        let len = text.floor_char_boundary(capacity - 1);
        out[..len].copy_from_slice(&text.as_bytes()[..len]);
        out[len] = 0;
        // Rack can allocate space for the full article and retry. Short
        // labels need only the original stack buffer.
        text.len()
    })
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
        let results = browser.results_in(entries());
        for (id, e) in out.iter_mut().zip(&results) {
            *id = e.index() as u32;
        }
        results.len().min(capacity)
    })
}

const _: () = assert!(size_of::<Frame>() == 1148);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unavailable_patch_silences_the_previous_processor() {
        let module = Engine::default();
        let mut frame: Frame = Frame::default();
        frame.inputs[0].channels = 1;
        frame.inputs[0].voltages[0] = 1.;
        frame.knobs[0] = 0.5;
        // SAFETY: The module and both name literals stay alive through these calls.
        unsafe {
            let previous = awc_find(c"BitShiftGain".as_ptr());
            assert!(awc_prepare(&module, previous, 0, 4, 48_000.));
            for _ in 0..4 {
                module.step(&mut frame);
            }
            assert_eq!(frame.outputs[0].get(0), 1.);
            let missing = awc_find(c"UnavailableEffect".as_ptr());
            assert_eq!(missing, u32::MAX);
            assert!(!awc_prepare(&module, missing, 0, 4, 48_000.));
            module.step(&mut frame);
            assert_eq!(frame.outputs[0].get(0), 0.);
        }
    }

    #[test]
    fn rack_can_retrieve_the_same_complete_utf8_articles_as_the_editor() {
        for e in entries() {
            let id = e.index() as u32;
            for (field, expected) in [
                (2, e.summary),
                (5, e.guide),
                (6, e.signal_path),
                (7, e.article),
            ] {
                let mut small = [0; 32];
                // SAFETY: Both calls lend exclusive arrays with their actual capacities.
                let length = unsafe { awc_text(id, field, 0, 0., small.as_mut_ptr(), small.len()) };
                assert_eq!(length, expected.len());
                let prefix = CStr::from_bytes_until_nul(&small)
                    .unwrap()
                    .to_str()
                    .unwrap();
                assert!(expected.starts_with(prefix));
                let mut full = vec![0xff; length + 1];
                // SAFETY: The initialized Vec includes space for the terminating NUL.
                let needed = unsafe { awc_text(id, field, 0, 0., full.as_mut_ptr(), full.len()) };
                assert_eq!(needed, length);
                assert_eq!(
                    CStr::from_bytes_with_nul(&full).unwrap().to_str().unwrap(),
                    expected
                );
            }
        }
    }
}
