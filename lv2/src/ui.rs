//! LV2 X11 UI. The intermediate XID is the widget returned to the host.
//! The GPUI child belongs to the same process as its console meter feed.
use super::{
    FIRST, UI, URI,
    plugin::{Plugin, feature},
};
use airwindows_panel::Edit;
use lv2_sys::{
    LV2_Feature, LV2_INSTANCE_ACCESS_URI, LV2_UI__idleInterface, LV2_UI__parent, LV2_UI__resize,
    LV2_UI__touch, LV2UI_Controller, LV2UI_Descriptor, LV2UI_Handle, LV2UI_Idle_Interface,
    LV2UI_Resize, LV2UI_Touch, LV2UI_Widget, LV2UI_Write_Function,
};
use raw_window_handle::{RawWindowHandle, WindowHandle, XcbWindowHandle};
use rs_consolidated::{EditorSize, SLOTS};
use rs_consolidated_editor::{Change, Editor};
use std::{
    ffi::{CStr, c_char, c_void},
    num::NonZeroU32,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::{null, null_mut},
    rc::Rc,
};
use x11rb::{
    COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT,
    connection::Connection,
    protocol::xproto::{ConfigureWindowAux, ConnectionExt, CreateWindowAux, WindowClass},
    rust_connection::RustConnection,
};

struct Widget {
    // Drop the GPUI child before closing the connection that owns its parent.
    editor: Editor,
    connection: RustConnection,
    id: u32,
}

unsafe extern "C" fn open(
    _: *const LV2UI_Descriptor,
    uri: *const c_char,
    _: *const c_char,
    write: LV2UI_Write_Function,
    controller: LV2UI_Controller,
    out: *mut LV2UI_Widget,
    features: *const *const LV2_Feature,
) -> LV2UI_Handle {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: The host supplies a NUL-terminated plug-in URI.
        if uri.is_null() || out.is_null() || unsafe { CStr::from_ptr(uri) } != URI {
            return None;
        }
        let write = write?;
        // SAFETY: The host supplies typed feature payloads valid until editor cleanup.
        let (plugin, parent, touch, resize) = unsafe {
            let instance = feature(features, LV2_INSTANCE_ACCESS_URI)?.cast::<Plugin>();
            let parent = feature(features, LV2_UI__parent)? as usize;
            let touch = feature(features, LV2_UI__touch).map(|p| *p.cast::<LV2UI_Touch>());
            let resize = feature(features, LV2_UI__resize).map(|p| *p.cast::<LV2UI_Resize>());
            (&*instance, u32::try_from(parent).ok()?, touch, resize)
        };
        let size = plugin.session.size();
        let (connection, _) = x11rb::connect(None).ok()?;
        let id = connection.generate_id().ok()?;
        connection
            .create_window(
                COPY_DEPTH_FROM_PARENT,
                id,
                parent,
                0,
                0,
                size.width as u16,
                size.height as u16,
                0,
                WindowClass::INPUT_OUTPUT,
                COPY_FROM_PARENT,
                &CreateWindowAux::new(),
            )
            .ok()?
            .check()
            .ok()?;
        let session = plugin.session.clone();
        let notify = Rc::new(move |change| {
            let set = |i: usize, v: f32| {
                // SAFETY: The idle callback runs on the host UI thread. Protocol
                // zero transfers exactly one float before write returns.
                unsafe { write(controller, (FIRST + i) as u32, 4, 0, (&raw const v).cast()) };
            };
            match change {
                Change::Gesture(Edit::Set(i, x)) => set(i, x),
                Change::Gesture(edit @ (Edit::Begin(i) | Edit::End(i))) => {
                    if let Some(t) = touch
                        && let Some(f) = t.touch
                    {
                        // SAFETY: The host feature and handle are valid for the life of this UI.
                        unsafe { f(t.handle, (FIRST + i) as u32, matches!(edit, Edit::Begin(_))) };
                    }
                }
                Change::Selection => {
                    for i in 0..SLOTS {
                        set(i, session.value(i));
                    }
                }
                Change::Player(_) | Change::Gesture(_) => {}
            }
        });
        let raw = RawWindowHandle::Xcb(XcbWindowHandle::new(NonZeroU32::new(id)?));
        // SAFETY: The newly created XID outlives the editor and its display connection.
        let parent = unsafe { WindowHandle::borrow_raw(raw) };
        let editor = Editor::attach(&plugin.session, parent, notify).ok()?;
        connection.map_window(id).ok()?.check().ok()?;
        if !editor.show() {
            return None;
        }
        if let Some(r) = resize
            && let Some(f) = r.ui_resize
        {
            // SAFETY: Use the host-provided resize feature during construction.
            unsafe { f(r.handle, size.width as i32, size.height as i32) };
        }
        let view = Box::new(Widget {
            editor,
            connection,
            id,
        });
        // SAFETY: The host allocated an output slot for the widget's X11 handle.
        unsafe { out.write(id as usize as *mut c_void) };
        Some(Box::into_raw(view).cast())
    }))
    .ok()
    .flatten()
    .unwrap_or(null_mut())
}

unsafe extern "C" fn close(handle: LV2UI_Handle) {
    if !handle.is_null() {
        // SAFETY: The host returns this UI allocation exactly once.
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            drop(Box::from_raw(handle.cast::<Widget>()))
        }));
    }
}
unsafe extern "C" fn idle(handle: LV2UI_Handle) -> i32 {
    // SAFETY: Only a host UI thread calls this for a live UI.
    let Some(view) = (unsafe { handle.cast::<Widget>().as_ref() }) else {
        return 1;
    };
    catch_unwind(AssertUnwindSafe(|| view.editor.poll())).map_or(1, |()| 0)
}

unsafe extern "C" fn resize(handle: LV2UI_Handle, width: i32, height: i32) -> i32 {
    // SAFETY: For an extension-provided resize function the handle is the UI.
    let Some(view) = (unsafe { handle.cast::<Widget>().as_ref() }) else {
        return 1;
    };
    let size = EditorSize {
        width: width as u32,
        height: height as u32,
    };
    if size != size.constrained() {
        return 1;
    }
    let request = ConfigureWindowAux::new()
        .width(size.width)
        .height(size.height);
    catch_unwind(AssertUnwindSafe(|| {
        view.connection
            .configure_window(view.id, &request)
            .ok()?
            .check()
            .ok()?;
        view.editor.resize(size).then_some(())
    }))
    .ok()
    .flatten()
    .map_or(1, |()| 0)
}

struct Resize(LV2UI_Resize);
// SAFETY: This table contains a null handle and a static entry point only.
unsafe impl Sync for Resize {}
static RESIZE: Resize = Resize(LV2UI_Resize {
    handle: null_mut(),
    ui_resize: Some(resize),
});
static IDLE: LV2UI_Idle_Interface = LV2UI_Idle_Interface { idle: Some(idle) };
unsafe extern "C" fn extension(uri: *const c_char) -> *const c_void {
    if uri.is_null() {
        return null();
    }
    // SAFETY: The UI host supplies a NUL-terminated URI.
    let name = unsafe { CStr::from_ptr(uri) }.to_bytes_with_nul();
    if name == LV2_UI__idleInterface {
        (&raw const IDLE).cast()
    } else if name == LV2_UI__resize {
        (&raw const RESIZE.0).cast()
    } else {
        null()
    }
}

struct Descriptor(LV2UI_Descriptor);
// SAFETY: The descriptor contains only static strings and functions.
unsafe impl Sync for Descriptor {}
static DESCRIPTOR: Descriptor = Descriptor(LV2UI_Descriptor {
    URI: UI.as_ptr(),
    instantiate: Some(open),
    cleanup: Some(close),
    // The shared session already receives all host control and state changes.
    port_event: None,
    extension_data: Some(extension),
});
#[unsafe(no_mangle)]
extern "C" fn lv2ui_descriptor(index: u32) -> *const LV2UI_Descriptor {
    if index == 0 { &DESCRIPTOR.0 } else { null() }
}
