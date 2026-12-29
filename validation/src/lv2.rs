//! Exercise the Linux release module through the public LV2 C interfaces.
use crate::{N, RATES, gesture::Edits, samples};
use airwindows_panel::Edit;
use anyhow::{Context, Result, ensure};
use libloading::Library;
use lv2_sys::{
    LV2_ATOM__Chunk, LV2_ATOM__String, LV2_Descriptor, LV2_Feature, LV2_Handle,
    LV2_INSTANCE_ACCESS_URI, LV2_STATE__interface, LV2_State_Interface, LV2_State_Status,
    LV2_State_Status_LV2_STATE_ERR_NO_FEATURE as NO_FEATURE, LV2_UI__idleInterface, LV2_UI__parent,
    LV2_UI__resize, LV2_UI__touch, LV2_URID__map, LV2_URID_Map, LV2UI_Descriptor,
    LV2UI_Idle_Interface, LV2UI_Resize, LV2UI_Touch,
};
use rs_consolidated::catalog::{Entry, GALACTIC, entries, find};
use rs_consolidated::{COUNT, EditorSize, Layout, Parameters, STATE_SIZE, Session};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr::{null, null_mut},
};

const URI: &CStr = c"https://github.com/robhanlon22/rsAirwindowsConsolidated#lv2";

unsafe extern "C" fn map(_: *mut c_void, uri: *const c_char) -> u32 {
    // SAFETY: LV2 calls the mapper with a valid NUL-terminated URI.
    let value = unsafe { CStr::from_ptr(uri) };
    if value.to_bytes_with_nul() == LV2_ATOM__Chunk {
        1
    } else if value.to_bytes_with_nul() == LV2_ATOM__String {
        2
    } else if value.to_bytes().ends_with(b"#session") {
        3
    } else if value.to_bytes().ends_with(b"#effect") {
        4
    } else {
        0
    }
}

#[derive(Default)]
struct Memory {
    key: u32,
    ty: u32,
    data: Vec<u8>,
}

unsafe extern "C" fn store(
    context: *mut c_void,
    key: u32,
    value: *const c_void,
    len: usize,
    ty: u32,
    flags: u32,
) -> LV2_State_Status {
    if flags & 3 != 3 || key != 3 || ty != 1 || len != STATE_SIZE || value.is_null() {
        return 1;
    }
    // SAFETY: The test passes a live Memory as context and the plug-in lends len bytes.
    unsafe {
        *context.cast::<Memory>() = Memory {
            key,
            ty,
            data: std::slice::from_raw_parts(value.cast(), len).to_vec(),
        };
    }
    0
}
unsafe extern "C" fn get(
    context: *mut c_void,
    key: u32,
    len: *mut usize,
    ty: *mut u32,
    flags: *mut u32,
) -> *const c_void {
    // SAFETY: The host lends this Memory and the plug-in supplies writable out-parameters.
    unsafe {
        let m = &*context.cast::<Memory>();
        if key != m.key {
            return null();
        }
        len.write(m.data.len());
        ty.write(m.ty);
        flags.write(3);
        m.data.as_ptr().cast()
    }
}

struct Instance<'a>(&'a LV2_Descriptor, LV2_Handle);
impl Drop for Instance<'_> {
    fn drop(&mut self) {
        // SAFETY: This is the sole owner of the live LV2 instance.
        unsafe { self.0.cleanup.expect("cleanup")(self.1) };
    }
}

pub(super) fn check(path: &Path, gui: bool) -> Result<()> {
    // SAFETY: Only load the release binary built by this workspace. No host
    // pointer or descriptor is retained after the library goes out of scope.
    let library = unsafe { Library::new(path) }?;
    // SAFETY: These exported symbols have the exact LV2 entry signatures.
    let desc = unsafe {
        let symbol =
            library.get::<unsafe extern "C" fn(u32) -> *const LV2_Descriptor>(b"lv2_descriptor")?;
        ensure!(symbol(1).is_null());
        symbol(0).as_ref().context("missing LV2 descriptor")?
    };
    let mut mapper = LV2_URID_Map {
        handle: null_mut(),
        map: Some(map),
    };
    let feature = LV2_Feature {
        URI: LV2_URID__map.as_ptr().cast(),
        data: (&raw mut mapper).cast(),
    };
    let features = [&raw const feature, null()];
    // SAFETY: The descriptor points into library. The mapping table and
    // state callbacks remain valid for all calls below.
    let state = unsafe {
        ensure!(CStr::from_ptr(desc.URI) == URI);
        let ext = desc.extension_data.context("no LV2 state interface")?;
        ext(LV2_STATE__interface.as_ptr().cast())
            .cast::<LV2_State_Interface>()
            .as_ref()
            .context("state")?
    };
    let console = find("ConsoleX3").context("console")?;
    // Test all rates with a mapper at creation and one audio-only host
    // that can supply a mapper later, just for an individual state call.
    let empty = [null()];
    let cases = RATES
        .iter()
        .map(|&rate| (rate, true))
        .chain([(48000., false)]);
    for (rate, mapped) in cases {
        let (initial, properties) = if mapped {
            (features.as_ptr(), empty.as_ptr())
        } else {
            (empty.as_ptr(), features.as_ptr())
        };
        let mut controls: [f32; COUNT] = std::array::from_fn(|i| GALACTIC.default_value(i));
        let mut planes = samples(|x| x as f32);
        let mut latency = -1f32;
        let session = Session::new(console);
        // SAFETY: Local buffers outlive the instance. The two outputs deliberately
        // alias the opposite inputs. The host sends exactly N frames at run.
        unsafe {
            let instance =
                desc.instantiate.context("instantiate")?(desc, rate, c"./".as_ptr(), initial);
            ensure!(!instance.is_null());
            let unit = Instance(desc, instance);
            let connect = desc.connect_port.context("connect")?;
            for (i, plane) in planes.iter_mut().enumerate() {
                let ptr = plane.as_mut_ptr().cast();
                connect(instance, i as u32, ptr);
                connect(instance, 3 - i as u32, ptr);
            }
            for (i, x) in controls.iter_mut().enumerate() {
                connect(instance, (4 + i) as u32, (&raw mut *x).cast());
            }
            connect(instance, (4 + COUNT) as u32, (&raw mut latency).cast());
            let save = state.save.context("save")?;
            let restore = state.restore.context("restore")?;
            if !mapped {
                let mut saved = Memory::default();
                let data = (&raw mut saved).cast();
                ensure!(save(instance, Some(store), data, 0, empty.as_ptr()) == NO_FEATURE);
                ensure!(restore(instance, Some(get), data, 0, empty.as_ptr()) == NO_FEATURE);
                // Run before providing *any* URIDs, then use a one-call
                // mapper to identify the user's startup effect for comparison.
                desc.activate.context("activation")?(instance);
                desc.run.context("run")?(instance, N as u32);
                ensure!(save(instance, Some(store), data, 0, properties) == 0);
                let startup = Session::default();
                startup.restore(&saved.data).context("LV2 startup state")?;
                let delay = startup
                    .activate(rate, Layout::Stereo)
                    .context("startup rate")?;
                ensure!(latency == delay as f32);
                let mut actual = planes.clone();
                actual.swap(0, 1);
                crate::reference::automated(&startup, actual, &[])?;
                for (out, input) in planes.iter_mut().zip(samples(|x| x as f32)) {
                    out.copy_from_slice(&input);
                }
            }
            let preset = |entry: &Entry| -> Result<Memory> {
                let name = entry.metadata.name;
                let mut preset = Memory {
                    key: 4,
                    ty: 2,
                    data: CString::new(name)?.into_bytes_with_nul(),
                };
                ensure!(
                    restore(instance, Some(get), (&raw mut preset).cast(), 0, properties) == 0,
                    "LV2 preset {name}"
                );
                let mut saved = Memory::default();
                ensure!(
                    save(
                        instance,
                        Some(store),
                        (&raw mut saved).cast(),
                        0,
                        properties
                    ) == 0
                );
                ensure!(
                    saved.data == Session::new(entry).state(),
                    "LV2 state {name}"
                );
                Ok(saved)
            };
            if mapped && rate == 48000. {
                for entry in entries() {
                    preset(entry)?;
                }
            }
            let mut saved = preset(console)?;
            saved.data.truncate(11);
            ensure!(restore(instance, Some(get), (&raw mut saved).cast(), 0, properties) != 0);
            session.set_size(EditorSize {
                width: 960,
                height: 600,
            });
            saved.data = session.state().into();
            ensure!(restore(instance, Some(get), (&raw mut saved).cast(), 0, properties) == 0);
            if gui && mapped && rate == 48000. {
                view(&library, instance)?;
                // Restore the fader before comparing audio with the factory preset.
                ensure!(restore(instance, Some(get), (&raw mut saved).cast(), 0, properties) == 0);
            }
            let delay = session.activate(rate, Layout::Stereo).context("LV2 rate")?;
            desc.activate.context("activation")?(instance);
            let run = desc.run.context("run")?;
            run(instance, 0);
            run(instance, N as u32);
            ensure!(latency == delay as f32);
            planes.swap(0, 1);
            crate::reference::automated(&session, planes, &[])?;
            drop(unit);
        }
    }
    println!(
        "LV2 audio without URIDs, console presets, state and crossed buffers passed at {} rates. Window checks {gui}",
        RATES.len()
    );
    Ok(())
}

unsafe extern "C" fn write(
    data: *mut c_void,
    port: u32,
    size: u32,
    format: u32,
    value: *const c_void,
) {
    let x = if (size, format) == (4, 0) && !value.is_null() {
        // SAFETY: A control event supplies one float for this call.
        unsafe { value.cast::<f32>().read_unaligned() }
    } else {
        f32::NAN
    };
    // SAFETY: The host retains the log through UI cleanup.
    unsafe { &*data.cast::<Edits>() }.push(Edit::Set(port as usize, x));
}

unsafe extern "C" fn touch(data: *mut c_void, port: u32, grabbed: bool) {
    // SAFETY: The touch feature and controller point at the same live log.
    let edits = unsafe { &*data.cast::<Edits>() };
    edits.push(if grabbed {
        Edit::Begin(port as usize)
    } else {
        Edit::End(port as usize)
    });
}

fn view(library: &Library, instance: LV2_Handle) -> Result<()> {
    // SAFETY: The X11 parent and plug-in instance remain live through cleanup.
    // The loaded module exports the LV2 UI descriptor for this exact type.
    unsafe {
        let api = library
            .get::<unsafe extern "C" fn(u32) -> *const LV2UI_Descriptor>(b"lv2ui_descriptor")?;
        ensure!(api(1).is_null());
        let ui = api(0).as_ref().context("LV2 UI")?;
        let open = ui.instantiate.context("open")?;
        let close = ui.cleanup.context("close")?;
        let extension = ui.extension_data.context("extension")?;
        let resize = extension(LV2_UI__resize.as_ptr().cast())
            .cast::<LV2UI_Resize>()
            .as_ref()
            .context("resize")?
            .ui_resize
            .context("resize callback")?;
        let idle = extension(LV2_UI__idleInterface.as_ptr().cast())
            .cast::<LV2UI_Idle_Interface>()
            .as_ref()
            .context("idle")?
            .idle
            .context("idle callback")?;
        for reopen in [false, true] {
            let mut parent = crate::parent_window()?;
            let xid = LV2_Feature {
                URI: LV2_UI__parent.as_ptr().cast(),
                data: parent.ptr(),
            };
            let access = LV2_Feature {
                URI: LV2_INSTANCE_ACCESS_URI.as_ptr().cast(),
                data: instance,
            };
            let edits = Edits::default();
            let controller = (&raw const edits).cast_mut().cast();
            let mut touches = LV2UI_Touch {
                handle: controller,
                touch: Some(touch),
            };
            let automation = LV2_Feature {
                URI: LV2_UI__touch.as_ptr().cast(),
                data: (&raw mut touches).cast(),
            };
            let features = [
                &raw const xid,
                &raw const access,
                &raw const automation,
                null(),
            ];
            let mut widget = null_mut();
            let view = open(
                ui,
                URI.as_ptr(),
                c"./".as_ptr(),
                Some(write),
                controller,
                &raw mut widget,
                features.as_ptr(),
            );
            ensure!(!view.is_null() && !widget.is_null());
            let result = (|| -> Result<()> {
                if !reopen {
                    ensure!(idle(view) == 0);
                    parent.verify_child()?;
                }
                // A host can request a new size before the first idle callback.
                ensure!(resize(view, 0, 0) != 0 && resize(view, 799, 500) != 0);
                for (width, height) in [(880, 550), (1200, 500), (800, 760), (960, 600)] {
                    ensure!(resize(view, width, height) == 0 && idle(view) == 0);
                    parent.resize_and_verify(width.try_into()?, height.try_into()?)?;
                }
                if crate::gesture::enabled() {
                    // ConsoleX3's output fader is control 21, after four audio ports.
                    parent.drag((934, 547), (934, 510), usize::from(reopen), || {
                        if idle(view) != 0 {
                            return (0, true);
                        }
                        edits.progress()
                    })?;
                    edits.finish(4 + 21)?;
                }
                Ok(())
            })();
            close(view);
            result?;
            parent.detached()?;
        }
    }
    Ok(())
}
