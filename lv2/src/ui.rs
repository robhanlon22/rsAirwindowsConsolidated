//! Adapt Consolidated edits to LV2 control ports and host touch gestures.
use super::{FIRST, UI, URI, plugin::Plugin};
use airwindows_lv2_core::{instance, ui};
use airwindows_panel::Edit;
use lv2_sys::{
    LV2_Feature, LV2UI_Controller, LV2UI_Descriptor, LV2UI_Handle, LV2UI_Touch, LV2UI_Widget,
    LV2UI_Write_Function,
};
use rs_consolidated::{EditorSize, SLOTS};
use rs_consolidated_editor::{Change, Editor};
use std::{
    ffi::{CStr, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::{null, null_mut},
    rc::Rc,
};

struct Console(Editor);

impl ui::Editor for Console {
    fn show(&self) -> bool {
        self.0.show()
    }

    fn poll(&self) {
        self.0.poll();
    }

    fn resize(&self, width: u32, height: u32) -> bool {
        let size = EditorSize { width, height };
        size == size.constrained() && self.0.resize(size)
    }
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
        // SAFETY: The URI identifies our in-process instance. The host keeps
        // it alive until the matching UI cleanup.
        let plugin = unsafe { instance::<Plugin>(features) }?;
        let size = plugin.session.size();
        let session = plugin.session.clone();
        let notify = |touch: Option<LV2UI_Touch>| {
            Rc::new(move |change| {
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
                            unsafe {
                                f(t.handle, (FIRST + i) as u32, matches!(edit, Edit::Begin(_)))
                            };
                        }
                    }
                    Change::Selection => {
                        for i in 0..SLOTS {
                            set(i, session.value(i));
                        }
                    }
                    Change::Player(_) | Change::Gesture(_) => {}
                }
            })
        };
        // SAFETY: The host supplies a writable widget slot, a parent XID and
        // UI-thread features that outlive the editor.
        unsafe {
            ui::open(features, out, size.width, size.height, |parent, touch| {
                Editor::attach(&plugin.session, parent, notify(touch))
                    .ok()
                    .map(Console)
            })
        }
    }))
    .ok()
    .flatten()
    .unwrap_or(null_mut())
}

struct Descriptor(LV2UI_Descriptor);
// SAFETY: The descriptor contains only static strings and functions.
unsafe impl Sync for Descriptor {}
static DESCRIPTOR: Descriptor = Descriptor(LV2UI_Descriptor {
    URI: UI.as_ptr(),
    instantiate: Some(open),
    cleanup: Some(ui::close::<Console>),
    // The shared session already receives all host control and state changes.
    port_event: None,
    extension_data: Some(ui::extension::<Console>),
});
#[unsafe(no_mangle)]
extern "C" fn lv2ui_descriptor(index: u32) -> *const LV2UI_Descriptor {
    if index == 0 { &DESCRIPTOR.0 } else { null() }
}
